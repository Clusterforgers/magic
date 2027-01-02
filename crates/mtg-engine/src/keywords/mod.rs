//! Keyword abilities: one rules value per keyword, each in its own file (`docs/cards-dsl.md`, Keywords).
//!
//! A keyword task replaces its stub, adds its `Caps` entry and answers the hooks of [`KeywordRules`] the
//! engine asks about: blocking, attacking, damage, targeting, timing and destruction. The engine reads the
//! keywords an object has through [`keywords_of`] and the helpers below it, never from the rules of the card.

pub(crate) mod affinity;
mod afflict;
mod afterlife;
pub(crate) mod aftermath;
mod annihilator;
mod ascend;
pub(crate) mod awaken;
mod backup;
pub(crate) mod banding;
mod bargain;
mod battle_cry;
mod bestow;
mod blitz;
mod buyback;
mod c6_kw_exploit;
mod c6_kw_renown;
mod c9_emerge_emerge;
mod c9_emerge_harmonize;
mod cascade;
mod casualty;
mod changeling;
mod choose_a_background;
pub(crate) mod cipher;
pub(crate) mod cleave;
mod companion;
mod conspire;
mod convoke;
mod craft;
mod crew;
mod cumulative_upkeep;
mod cycling;
mod dash;
mod daybound;
mod deathtouch;
mod decayed;
mod defender;
mod delve;
mod demonstrate;
mod dethrone;
mod devoid;
mod devour;
mod disguise;
pub(crate) mod disturb;
mod doctors_companion;
mod double_strike;
mod dredge;
mod echo;
mod embalm;
mod enchant;
mod encore;
mod entwine;
pub(crate) mod epic;
mod equip;
mod escape;
mod eternalize;
mod evoke;
mod evolve;
mod exalted;
mod extort;
mod fabricate;
mod fading;
mod fear;
mod first_strike;
mod flash;
mod flashback;
mod flying;
mod for_mirrodin;
pub(crate) mod foretell;
mod fuse;
pub mod gift;
mod graft;
mod gravestorm;
mod haste;
mod haunt;
pub(crate) mod hexproof;
mod hideaway;
mod horsemanship;
mod improvise;
mod indestructible;
mod infect;
mod intimidate;
mod job_select;
mod jump_start;
mod kicker;
mod landwalk;
mod level_up;
mod lifelink;
mod living_weapon;
mod macro_keyword;
mod madness;
mod mayhem;
mod melee;
mod menace;
mod mentor;
mod miracle;
pub(crate) mod r116_beam_me_up;
mod r5510_fortify;
pub(crate) use equip::equips_planeswalkers;
mod morph;
mod multikicker;
mod mutate;
mod myriad;
mod nightbound;
pub(crate) mod ninjutsu;
mod offspring;
mod outlast;
mod overload;
mod paradigm;
mod partner;
mod partner_group;
mod partner_with;
mod persist;
pub(crate) mod plot;
pub(crate) mod protection;
#[cfg(test)]
mod provided;
mod prowess;
mod prowl;
mod r110_transfigure;
pub(crate) mod r282_compleated;
mod r282_cumulative_acts;
pub(crate) mod r282_more_than_meets;
mod r301_offering;
mod r6403_aura_swap;
mod r6f_flash_sacrifice;
mod ravenous;
mod reach;
mod rebound;
mod reconfigure;
mod recover;
mod replicate;
mod retrace;
mod riot;
mod ripple;
mod saddle;
mod scavenge;
mod shadow;
mod shroud;
mod skulk;
mod soulbond;
pub(crate) mod space_sculptor;
mod spectacle;
pub(crate) mod splice;
mod split_second;
mod squad;
mod start_your_engines;
mod station;
mod storied;
mod storm;
mod sunburst;
pub(crate) mod suspend;
mod toxic;
mod trample;
mod trample_over_planeswalkers;
mod transmute;
mod typecycling;
mod umbra_armor;
mod undaunted;
mod undying;
mod unearth;
mod vanishing;
mod vigilance;
mod w2b_read_ahead;
mod w7e_phasing;
mod ward;
mod wither;

use std::fmt::Debug;

use mtg_cards::ability::Ability;
use mtg_cards::cost::Cost;
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::AbilityKind;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::ability_reader::keyword_abilities;
use crate::characteristics::controller_of_object;
use crate::combat::DamageForm;
use crate::object::{ObjectKind, ObjectRef};
use crate::snapshot::Snapshot;
use crate::state::GameState;

/// How a keyword changes the combat damage its holder deals.
// Independent switches the keyword tasks set by name, not the states of one machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DamageRules {
    /// Deals damage in the first-strike step.
    pub first_strike: bool,
    /// Deals damage in the first-strike step and in the regular one.
    pub double_strike: bool,
    /// Any damage it deals to a creature is lethal.
    pub deathtouch: bool,
    /// Assigns the rest of its damage to the player or planeswalker it attacks.
    pub trample: bool,
    /// Attacking a planeswalker, assigns the rest beyond lethal to it to its controller (CR 702.19c).
    pub over_planeswalkers: bool,
    /// Its controller gains that much life.
    pub lifelink: bool,
    /// Damage it deals to a creature is dealt as -1/-1 counters (wither, CR 702.80).
    pub wither: bool,
    /// Damage it deals to a creature is dealt as -1/-1 counters and to a player as poison counters (infect, CR 702.90).
    pub infect: bool,
    /// The poison counters a player dealt combat damage by it also gets (toxic, cumulative, CR 702.164).
    pub toxic: u32,
}

impl DamageRules {
    /// Both sets of rules at once: a creature with two keywords gets what each gives.
    #[must_use]
    pub const fn and(self, other: DamageRules) -> DamageRules {
        DamageRules {
            first_strike: self.first_strike || other.first_strike,
            double_strike: self.double_strike || other.double_strike,
            deathtouch: self.deathtouch || other.deathtouch,
            trample: self.trample || other.trample,
            over_planeswalkers: self.over_planeswalkers || other.over_planeswalkers,
            lifelink: self.lifelink || other.lifelink,
            wither: self.wither || other.wither,
            infect: self.infect || other.infect,
            toxic: self.toxic.saturating_add(other.toxic),
        }
    }

    /// What the damage it deals does to what it hurts: infect before wither.
    pub const fn form(self) -> DamageForm {
        if self.infect {
            DamageForm::Infect
        } else if self.wither {
            DamageForm::Wither
        } else {
            DamageForm::Normal
        }
    }

    /// Whether the holder deals damage in the first-strike step.
    pub const fn strikes_first(self) -> bool {
        self.first_strike || self.double_strike
    }
}

/// What has keywords that protect it: a permanent or a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    /// A permanent.
    Object(ObjectId),
    /// A player.
    Player(PlayerId),
}

/// What damage, an attachment, a blocker, a spell or an ability comes from, as protection reads it: the object, and the
/// snapshots that say how it was if it has gone (last-known information, CR 608.2h).
#[derive(Debug, Clone, Copy)]
pub struct Source<'a> {
    /// The object.
    pub object: ObjectRef,
    /// How objects that have changed zones were.
    pub snapshots: &'a [&'a Snapshot],
    /// A rule makes it a colorless source of damage, and the damage it would deal is judged (CR 609.7).
    pub r6097_colorless: bool,
    /// The player who casts it, while the cast is announced and the card still lies where it is cast from: it is a spell
    /// on the stack already (CR 601.2a).
    pub cast_by: Option<PlayerId>,
    /// The X announced for that cast, which its mana value counts (CR 202.3e); none before one is.
    pub cast_x: Option<u32>,
}

impl Source<'static> {
    /// The object `id` as it is now.
    pub(crate) fn live(state: &GameState, id: ObjectId) -> Option<Source<'static>> {
        state.object(id).map(|object| Source {
            object: object.reference(),
            snapshots: &[],
            r6097_colorless: false,
            cast_by: None,
            cast_x: None,
        })
    }
}

/// What paying an optional cost does, which says what reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionalKind {
    /// Kicker or multikicker: read as `Condition::Kicked` and `Amount::Kicks`.
    Kicker,
    /// Replicate or squad: read as `Amount::KeywordPaid`; the spell is not kicked (CR 702.33d).
    Repeated,
    /// Buyback: the spell returns to its owner's hand as it resolves.
    Buyback,
    /// Entwine: every mode is chosen.
    Entwine,
    /// "As an additional cost to cast this spell, you may ...": read as `Condition::AdditionalCostPaid`.
    Additional,
    /// Gift: the caster promises an opponent a gift, read as `Condition::AdditionalCostPaid` and `Ref::Promised`; the cost is offered once for each opponent.
    Gift,
    /// Sticker kicker, which a static ability gives the spell (`Rule::R114StickerKicker`): a ticket and a sticker on the
    /// spell as it is cast; it counts as a kick for other objects (`Pred::Kicked`).
    R114StickerKicker,
    /// Any amount of mana a static ability lets the caster pay (`Rule::R6012fPayAnyAmount`), {1} each time: the permanent
    /// the spell becomes enters with a +1/+1 counter for each.
    R6012fPayAnyAmount,
}

/// A cost a keyword lets the caster pay in addition: kicker, multikicker, buyback and entwine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdditionalCost {
    /// The keyword as the card prints it, before its cost: `Kicker`.
    pub name: &'static str,
    /// What paying it once costs.
    pub cost: Cost,
    /// Whether it may be paid any number of times (multikicker) and not only once.
    pub repeatable: bool,
    /// What paying it does.
    pub kind: OptionalKind,
}

/// What a keyword does to the rules machinery; every hook defaults to doing nothing.
pub trait KeywordRules: Debug + Sync {
    /// Whether `blocker` may not block `attacker`, which has the keyword.
    fn restricts_blocking(
        &self,
        _state: &GameState,
        _keyword: &Keyword,
        _attacker: ObjectId,
        _blocker: ObjectId,
    ) -> bool {
        false
    }

    /// Whether `blocker`, which has the keyword, may not block `attacker` (shadow: only creatures with shadow).
    fn restricts_blocked(
        &self,
        _state: &GameState,
        _keyword: &Keyword,
        _attacker: ObjectId,
        _blocker: ObjectId,
    ) -> bool {
        false
    }

    /// Whether a holder of the keyword may block a creature whose `evasion` keyword restricts blocking.
    fn answers_evasion(&self, _keyword: &Keyword, _evasion: &Keyword) -> bool {
        false
    }

    /// The fewest creatures that may block the holder together, when any block it.
    fn min_blockers(&self, _keyword: &Keyword) -> usize {
        1
    }

    /// Whether the holder cannot be declared as an attacker.
    fn forbids_attacking(&self, _keyword: &Keyword) -> bool {
        false
    }

    /// Whether summoning sickness does not hold the holder back from attacking and from `{T}` abilities.
    fn ignores_summoning_sickness(&self, _keyword: &Keyword) -> bool {
        false
    }

    /// Whether declaring the holder as an attacker leaves it untapped.
    fn attacks_untapped(&self, _keyword: &Keyword) -> bool {
        false
    }

    /// Whether the holder is not destroyed by lethal damage, by deathtouch or by an effect that says destroy.
    fn is_indestructible(&self, _keyword: &Keyword) -> bool {
        false
    }

    /// Whether `holder`, which has the keyword, may not be targeted by a spell or ability of `source` that `controller` controls.
    fn restricts_targeting(
        &self,
        _state: &GameState,
        _keyword: &Keyword,
        _holder: ObjectId,
        _source: ObjectId,
        _controller: PlayerId,
    ) -> bool {
        false
    }

    /// Whether `holder`, a player who has the keyword, may not be targeted by a spell or ability that `controller` controls.
    fn restricts_player_targeting(
        &self,
        _state: &GameState,
        _keyword: &Keyword,
        _holder: PlayerId,
        _controller: PlayerId,
    ) -> bool {
        false
    }

    /// Whether the keyword protects `holder` from `source` (CR 702.16): damage from it is prevented, it can't enchant or
    /// equip the holder, can't block it and can't target it.
    fn protects_from(
        &self,
        _state: &GameState,
        _keyword: &Keyword,
        _holder: Holder,
        _source: Source<'_>,
    ) -> bool {
        false
    }

    /// How the keyword changes the combat damage its holder deals.
    fn modifies_damage(&self, _keyword: &Keyword) -> DamageRules {
        DamageRules::default()
    }

    /// Whether the keyword lets its holder be cast whenever its controller could cast an instant.
    fn grants_timing(&self, _keyword: &Keyword) -> bool {
        false
    }

    /// Whether a spell with the keyword on the stack stops players from casting spells and activating abilities that are
    /// not mana abilities (split second, CR 702.61).
    fn silences_players(&self, _keyword: &Keyword) -> bool {
        false
    }

    /// The abilities the keyword stands for, written in the DSL like any card.
    fn adds_abilities(&self, _keyword: &Keyword) -> Vec<Ability> {
        Vec::new()
    }

    /// The cost the keyword lets the caster pay in addition as the spell is announced (CR 601.2b, 702.33).
    fn additional_cost(&self, _keyword: &Keyword) -> Option<AdditionalCost> {
        None
    }
}

/// The rules of `keyword`.
pub fn rules(keyword: &Keyword) -> &'static dyn KeywordRules {
    match keyword {
        Keyword::Flash => &flash::Flash,
        Keyword::Flying => &flying::Flying,
        Keyword::Reach => &reach::Reach,
        Keyword::FirstStrike => &first_strike::FirstStrike,
        Keyword::DoubleStrike => &double_strike::DoubleStrike,
        Keyword::Deathtouch => &deathtouch::Deathtouch,
        Keyword::Trample => &trample::Trample,
        Keyword::TrampleOverPlaneswalkers => &trample_over_planeswalkers::TrampleOverPlaneswalkers,
        Keyword::Lifelink => &lifelink::Lifelink,
        Keyword::Vigilance => &vigilance::Vigilance,
        Keyword::Haste => &haste::Haste,
        Keyword::Menace => &menace::Menace,
        Keyword::Defender => &defender::Defender,
        Keyword::Indestructible => &indestructible::Indestructible,
        Keyword::Hexproof => &hexproof::Hexproof,
        Keyword::HexproofFrom(_) => &hexproof::HexproofFrom,
        Keyword::Shroud => &shroud::Shroud,
        Keyword::Protection(_) | Keyword::ProtectionSparing { .. } => &protection::Protection,
        Keyword::Prowess => &prowess::Prowess,
        Keyword::Convoke => &convoke::Convoke,
        Keyword::Delve => &delve::Delve,
        Keyword::Cascade => &cascade::Cascade,
        Keyword::Storm => &storm::Storm,
        Keyword::Partner => &partner::Partner,
        Keyword::Companion(_) => &companion::Companion,
        Keyword::BattleCry => &battle_cry::BattleCry,
        Keyword::Fuse => &fuse::Fuse,
        Keyword::Ward(_) => &ward::Ward,
        Keyword::Equip(_) => &equip::Equip,
        Keyword::Fortify(_) => &r5510_fortify::Fortify,
        Keyword::Reconfigure(_) => &reconfigure::Reconfigure,
        Keyword::LivingWeapon => &living_weapon::LivingWeapon,
        Keyword::Enchant(_) => &enchant::Enchant,
        Keyword::EnchantPlayer { .. } => &enchant::EnchantPlayer,
        Keyword::Cycling(_) => &cycling::Cycling,
        Keyword::Kicker(_) => &kicker::Kicker,
        Keyword::Buyback(_) => &buyback::Buyback,
        Keyword::Entwine(_) => &entwine::Entwine,
        Keyword::Multikicker(_) => &multikicker::Multikicker,
        Keyword::Flashback(_) => &flashback::Flashback,
        Keyword::Madness(_) => &madness::Madness,
        Keyword::Miracle(_) => &miracle::Miracle,
        Keyword::Dredge(_) => &dredge::Dredge,
        Keyword::Morph(_) | Keyword::Megamorph(_) => &morph::Morph,
        Keyword::Disguise(_) => &disguise::Disguise,
        Keyword::Suspend { .. } => &suspend::Suspend,
        Keyword::Evoke(_) => &evoke::Evoke,
        Keyword::Overload(_) => &overload::Overload,
        Keyword::PartnerWith(_) => &partner_with::PartnerWith,
        Keyword::Changeling => &changeling::Changeling,
        Keyword::Devoid => &devoid::Devoid,
        Keyword::Infect => &infect::Infect,
        Keyword::Myriad => &myriad::Myriad,
        Keyword::Crew(_) | Keyword::CrewOnce(_) => &crew::Crew,
        Keyword::Mutate(_) => &mutate::Mutate,
        Keyword::Encore(_) => &encore::Encore,
        Keyword::Squad(_) => &squad::Squad,
        Keyword::Foretell(_) => &foretell::Foretell,
        Keyword::Plot(_) => &plot::Plot,
        Keyword::Daybound => &daybound::Daybound,
        Keyword::Nightbound => &nightbound::Nightbound,
        Keyword::Wither => &wither::Wither,
        Keyword::Toxic(_) => &toxic::Toxic,
        Keyword::Fear => &fear::Fear,
        Keyword::Intimidate => &intimidate::Intimidate,
        Keyword::Landwalk(_) => &landwalk::Landwalk,
        Keyword::Skulk => &skulk::Skulk,
        Keyword::Shadow => &shadow::Shadow,
        Keyword::SplitSecond => &split_second::SplitSecond,
        Keyword::Undaunted => &undaunted::Undaunted,
        Keyword::PartnerGroup(_) => &partner_group::PartnerGroup,
        Keyword::DoctorsCompanion => &doctors_companion::DoctorsCompanion,
        Keyword::ChooseABackground => &choose_a_background::ChooseABackground,
        Keyword::Unearth(_) => &unearth::Unearth,
        Keyword::Escape(_) => &escape::Escape,
        Keyword::Rebound => &rebound::Rebound,
        Keyword::Paradigm => &paradigm::Paradigm,
        Keyword::Aftermath => &aftermath::Aftermath,
        Keyword::Disturb(_) => &disturb::Disturb,
        Keyword::MoreThanMeetsTheEye(_) => &r282_more_than_meets::MoreThanMeetsTheEye,
        Keyword::Bestow(_) => &bestow::Bestow,
        Keyword::Dash(_) | Keyword::Blitz(_) | Keyword::Prowl(_) | Keyword::Mayhem(_) => {
            cost_rules(keyword)
        }
        Keyword::Ninjutsu(_) | Keyword::CommanderNinjutsu(_) => &ninjutsu::Ninjutsu,
        Keyword::Echo(_) => &echo::Echo,
        Keyword::CumulativeUpkeep(_) => &cumulative_upkeep::CumulativeUpkeep,
        Keyword::CumulativeUpkeepActs { .. } => &r282_cumulative_acts::CumulativeUpkeepActs,
        Keyword::Compleated => &r282_compleated::Compleated,
        Keyword::Undying => &undying::Undying,
        Keyword::Persist => &persist::Persist,
        other => rules_of_later(other),
    }
}

/// A keyword that changes nothing.
#[derive(Debug)]
struct Unruled;

impl KeywordRules for Unruled {}

/// The rules of the keywords declared after persist, apart from `rules` so that neither outgrows a function's size.
fn rules_of_later(keyword: &Keyword) -> &'static dyn KeywordRules {
    match keyword {
        Keyword::Exalted => &exalted::Exalted,
        Keyword::Melee => &melee::Melee,
        Keyword::Mentor => &mentor::Mentor,
        Keyword::Dethrone => &dethrone::Dethrone,
        Keyword::Annihilator(_) => &annihilator::Annihilator,
        Keyword::Extort => &extort::Extort,
        Keyword::Evolve => &evolve::Evolve,
        Keyword::Vanishing(_) => &vanishing::Vanishing,
        Keyword::Fading(_) => &fading::Fading,
        Keyword::Backup { .. } => &backup::Backup,
        Keyword::Devour { .. } => &devour::Devour,
        Keyword::Casualty(_) => &casualty::Casualty,
        Keyword::Bargain => &bargain::Bargain,
        Keyword::Conspire => &conspire::Conspire,
        Keyword::Demonstrate => &demonstrate::Demonstrate,
        Keyword::Hideaway(_) => &hideaway::Hideaway,
        Keyword::Gift(_) => &gift::Gift,
        Keyword::Offspring(_) => &offspring::Offspring,
        Keyword::Ravenous => &ravenous::Ravenous,
        Keyword::Riot => &riot::Riot,
        Keyword::Decayed => &decayed::Decayed,
        Keyword::Fabricate(_) => &fabricate::Fabricate,
        Keyword::LevelUp(_) => &level_up::LevelUp,
        Keyword::Outlast(_) => &outlast::Outlast,
        Keyword::AuraSwap(_) => &r6403_aura_swap::AuraSwap,
        Keyword::Saddle(_) => &saddle::Saddle,
        Keyword::Saddled => &saddle::Saddled,
        Keyword::Station => &station::Station,
        Keyword::JumpStart => &jump_start::JumpStart,
        Keyword::Retrace => &retrace::Retrace,
        Keyword::Embalm(_) => &embalm::Embalm,
        Keyword::Eternalize(_) => &eternalize::Eternalize,
        Keyword::Improvise => &improvise::Improvise,
        Keyword::Affinity(_) => &affinity::Affinity,
        Keyword::Typecycling { .. } => &typecycling::Typecycling,
        Keyword::Scavenge(_) => &scavenge::Scavenge,
        Keyword::Transmute(_) => &transmute::Transmute,
        Keyword::R110Transfigure(_) => &r110_transfigure::R110Transfigure,
        Keyword::Awaken { .. } => &awaken::Awaken,
        Keyword::Gravestorm => &gravestorm::Gravestorm,
        Keyword::Sunburst => &sunburst::Sunburst,
        Keyword::Afterlife(_) => &afterlife::Afterlife,
        Keyword::Horsemanship => &horsemanship::Horsemanship,
        Keyword::Phasing => &w7e_phasing::Phasing,
        Keyword::Spectacle(_)
        | Keyword::Freerunning(_)
        | Keyword::Assist
        | Keyword::Prototype { .. } => &spectacle::Spectacle,
        Keyword::Craft(_) => &craft::Craft,
        Keyword::UmbraArmor => &umbra_armor::UmbraArmor,
        Keyword::Cipher => &cipher::Cipher,
        Keyword::Haunt => &haunt::Haunt,
        Keyword::Graft(_) => &graft::Graft,
        Keyword::Afflict(_) => &afflict::Afflict,
        Keyword::Replicate(_) => &replicate::Replicate,
        Keyword::Renown(_) => &c6_kw_renown::Renown,
        Keyword::Exploit => &c6_kw_exploit::Exploit,
        Keyword::Soulbond => &soulbond::Soulbond,
        Keyword::Emerge(_) | Keyword::R6701EmergeFromArtifact(_) => &c9_emerge_emerge::Emerge,
        Keyword::Offering(_) => &r301_offering::Offering,
        Keyword::Harmonize(_) => &c9_emerge_harmonize::Harmonize,
        Keyword::R116BeamMeUp(_) => &r116_beam_me_up::BeamMeUp,
        Keyword::ReadAhead => &w2b_read_ahead::ReadAhead,
        Keyword::Ascend => &ascend::Ascend,
        Keyword::Storied => &storied::Storied,
        Keyword::ForMirrodin => &for_mirrodin::ForMirrodin,
        Keyword::StartYourEngines => &start_your_engines::StartYourEngines,
        Keyword::JobSelect => &job_select::JobSelect,
        Keyword::EquipTo { .. } => &equip::EquipTo,
        Keyword::FlashSacrifice => &r6f_flash_sacrifice::FlashSacrifice,
        Keyword::Recover(_) => &recover::Recover,
        Keyword::Ripple(_) => &ripple::Ripple,
        Keyword::Epic => &epic::Epic,
        Keyword::Banding => &banding::Banding,
        Keyword::BandsWithOther(_) => &banding::BandsWithOther,
        Keyword::SpaceSculptor => &space_sculptor::SpaceSculptor,
        Keyword::Splice { .. } => &splice::Splice,
        Keyword::Cleave { .. } => &cleave::Cleave,
        Keyword::Macro { .. } | Keyword::MacroX { .. } => &macro_keyword::MacroKeyword,
        // The keywords before them are matched by `rules`.
        _ => &Unruled,
    }
}

/// The rules of the keywords that are an alternative cost to cast a creature or spell for: blitz, prowl and mayhem, and dash for the
/// rest.
fn cost_rules(keyword: &Keyword) -> &'static dyn KeywordRules {
    match keyword {
        Keyword::Blitz(_) => &blitz::Blitz,
        Keyword::Prowl(_) => &prowl::Prowl,
        Keyword::Mayhem(_) => &mayhem::Mayhem,
        _ => &dash::Dash,
    }
}

/// Whether an effect that takes `lost` from an object, or keeps it from having it, covers the keyword `held`: losing
/// hexproof is losing every "hexproof from [quality]" too (CR 702.11f).
pub(crate) fn goes_with(lost: &Keyword, held: &Keyword) -> bool {
    lost == held || *lost == Keyword::Hexproof && matches!(held, Keyword::HexproofFrom(_))
}

/// The keywords object `id` has now, in the order they are listed: the one reader of an object's keywords.
///
/// The keyword abilities of the object come first, as `ability_reader` lists them. Layer 6 joins here
/// (`docs/cards-dsl.md`, Triggers, replacement and layers): the continuous effects that add a keyword append to the
/// list in timestamp order, and a keyword the object already has is not listed twice, so nothing else in the engine
/// learns where a keyword came from. Effects apply to permanents only. An ability on the stack has no keywords of
/// its own.
pub fn keywords_of(state: &GameState, id: ObjectId) -> Vec<&Keyword> {
    let Some(object) = state.object(id) else {
        return Vec::new();
    };
    if object.kind() == ObjectKind::Ability {
        return Vec::new();
    }
    // The layers hold the permanents and the cards elsewhere that a static ability of the game names by zone.
    if let Some(held) = state.layers().get(id) {
        return held.keywords.iter().collect();
    }
    keyword_abilities(state, id)
}

/// Whether object `id` has `keyword` now.
pub fn has_keyword(state: &GameState, id: ObjectId, keyword: &Keyword) -> bool {
    keywords_of(state, id).contains(&keyword)
}

/// What the keywords of `id` do to the combat damage it deals.
pub(crate) fn damage_rules(state: &GameState, id: ObjectId) -> DamageRules {
    damage_rules_of(keywords_of(state, id))
}

/// What `keywords` do to the damage their holder deals: those of an object now, or those its snapshot holds.
pub(crate) fn damage_rules_of<'a>(keywords: impl IntoIterator<Item = &'a Keyword>) -> DamageRules {
    keywords
        .into_iter()
        .fold(DamageRules::default(), |all, keyword| {
            all.and(rules(keyword).modifies_damage(keyword))
        })
}

/// Whether a keyword stops `id` from being declared as an attacker.
pub(crate) fn forbids_attacking(state: &GameState, id: ObjectId) -> bool {
    keywords_of(state, id)
        .into_iter()
        .any(|keyword| rules(keyword).forbids_attacking(keyword))
}

/// Whether summoning sickness holds the permanent back from its `{T}` and `{Q}` abilities now: [`summoning_sick`] unless a
/// rule lets its abilities be activated as though it had haste.
pub fn sick_for_abilities(state: &GameState, id: ObjectId) -> bool {
    summoning_sick(state, id) && !crate::rules::ep24_abilities_as_though_haste(state, id)
}

/// Whether summoning sickness holds the permanent back from attacking and from `{T}` abilities now.
///
/// It has not been under its controller's control since their turn began and no keyword (haste) excuses it.
pub fn summoning_sick(state: &GameState, id: ObjectId) -> bool {
    let Some(object) = state.object(id) else {
        return false;
    };
    object
        .permanent()
        .is_some_and(|permanent| permanent.sick_for(controller_of_object(state, object)))
        && !keywords_of(state, id)
            .into_iter()
            .any(|keyword| rules(keyword).ignores_summoning_sickness(keyword))
}

/// Whether declaring `id` as an attacker leaves it untapped.
pub(crate) fn attacks_untapped(state: &GameState, id: ObjectId) -> bool {
    keywords_of(state, id)
        .into_iter()
        .any(|keyword| rules(keyword).attacks_untapped(keyword))
}

/// The fewest creatures that may block `id` together, when any do: 1 unless a keyword (menace) asks for more.
pub(crate) fn min_blockers(state: &GameState, id: ObjectId) -> usize {
    keywords_of(state, id)
        .into_iter()
        .map(|keyword| rules(keyword).min_blockers(keyword))
        .max()
        .unwrap_or(1)
        .max(crate::characteristics::blocker_limits(state, id).0)
        .max(crate::characteristics::r377_blocked_by_all(state, id))
}

/// Whether a keyword keeps `id` from being destroyed by lethal damage, deathtouch or an effect that says destroy.
///
/// Zero toughness is not destruction (CR 704.5f): the state-based action for it ignores this. The
/// `Destroy` primitive asks it before it moves a permanent.
pub fn is_indestructible(state: &GameState, id: ObjectId) -> bool {
    keywords_of(state, id)
        .into_iter()
        .any(|keyword| rules(keyword).is_indestructible(keyword))
}

/// The keywords player `id` has now: the one reader of a player's keywords.
///
/// These are the ones their setup gives them, then the ones the static abilities of layer 6 give them ("You have
/// hexproof."), each once.
pub fn player_keywords(state: &GameState, id: PlayerId) -> Vec<&Keyword> {
    let Some(player) = state.player(id) else {
        return Vec::new();
    };
    let mut held: Vec<&Keyword> = player.keywords().iter().collect();
    for keyword in state.layers().player_keywords(id) {
        if !held.contains(&keyword) {
            held.push(keyword);
        }
    }
    for keyword in crate::rules::granted_player_keywords(state, id) {
        if !held.contains(&keyword) {
            held.push(keyword);
        }
    }
    held
}

/// Whether a keyword of `holder` stops `controller`'s `source` from targeting it; `by` is the kind of ability that
/// targets, `None` for a spell.
pub(crate) fn protects(
    state: &GameState,
    holder: ObjectId,
    source: ObjectId,
    controller: PlayerId,
    by: Option<AbilityKind>,
) -> bool {
    keywords_of(state, holder).into_iter().any(|keyword| {
        (rules(keyword).restricts_targeting(state, keyword, holder, source, controller)
            || hexproof::r118_from_abilities(state, keyword, holder, controller, by))
            && !crate::combat_quirks::ignores_protection(
                state,
                crate::combat_quirks::Holder::Object(holder),
                keyword,
                controller,
            )
    })
}

/// Whether a keyword of the player `holder` stops `controller`'s spell or ability from targeting them.
pub(crate) fn protects_player(state: &GameState, holder: PlayerId, controller: PlayerId) -> bool {
    player_keywords(state, holder).into_iter().any(|keyword| {
        rules(keyword).restricts_player_targeting(state, keyword, holder, controller)
            && !crate::combat_quirks::ignores_protection(
                state,
                crate::combat_quirks::Holder::Player(holder),
                keyword,
                controller,
            )
    })
}

/// Whether a keyword of `holder` protects it from `source` (CR 702.16): the one reader of protection for damage,
/// attachments, blocking and targeting.
pub(crate) fn protected_from(state: &GameState, holder: Holder, source: Source<'_>) -> bool {
    let held: Vec<&Keyword> = match holder {
        Holder::Object(id) => keywords_of(state, id),
        Holder::Player(id) => player_keywords(state, id),
    };
    held.into_iter()
        .any(|keyword| rules(keyword).protects_from(state, keyword, holder, source))
}

/// [`stops_block_between`] for two creatures by id.
#[cfg(test)]
pub(crate) fn stops_block(state: &GameState, attacker: ObjectId, blocker: ObjectId) -> bool {
    stops_block_between(
        state,
        &Combatant::of(state, attacker),
        &Combatant::of(state, blocker),
    )
}

/// A creature of a block declaration with its keywords, read once, so each pair of an attacker and a blocker is judged
/// without reading either again.
pub(crate) struct Combatant<'a> {
    id: ObjectId,
    keywords: Vec<&'a Keyword>,
    source: Option<Source<'static>>,
}

impl<'a> Combatant<'a> {
    /// The creature `id` as it is now.
    pub(crate) fn of(state: &'a GameState, id: ObjectId) -> Combatant<'a> {
        Combatant {
            id,
            keywords: keywords_of(state, id),
            source: Source::live(state, id),
        }
    }
}

/// Whether a keyword of the attacker stops the blocker from blocking it: menace-like restrictions, the blocker's own
/// (reach, landwalk answers), and protection of the attacker from the blocker (the keywords `protected_from` reads).
pub(crate) fn stops_block_between(
    state: &GameState,
    attacker: &Combatant<'_>,
    blocker: &Combatant<'_>,
) -> bool {
    let (a, b) = (attacker.id, blocker.id);
    attacker
        .keywords
        .iter()
        .any(|keyword| rules(keyword).restricts_blocking(state, keyword, a, b))
        || blocker
            .keywords
            .iter()
            .any(|keyword| rules(keyword).restricts_blocked(state, keyword, a, b))
        || blocker.source.is_some_and(|source| {
            attacker.keywords.iter().any(|keyword| {
                rules(keyword).protects_from(state, keyword, Holder::Object(a), source)
            })
        })
}

/// Whether a keyword lets the card be cast whenever an instant could be.
pub(crate) fn grants_instant_timing(state: &GameState, id: ObjectId) -> bool {
    keywords_of(state, id)
        .into_iter()
        .any(|keyword| rules(keyword).grants_timing(keyword))
        || crate::ce8_own_flash::has(state, id)
}

/// Whether a card with a flash that costs its permanent ([`Keyword::FlashSacrifice`]) is cast off sorcery timing by the
/// leave of something else: another effect gives it flash or has it cast as it resolves, or it is a free cast.
pub(crate) fn r6f_cast_by_another_leave(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: Option<mtg_cards::value::CastWay>,
) -> bool {
    let held = keywords_of(state, id);
    held.iter()
        .any(|keyword| matches!(keyword, Keyword::FlashSacrifice))
        && (state.resolving().is_some()
            || way == Some(mtg_cards::value::CastWay::Free)
            || held.iter().any(|keyword| {
                !matches!(keyword, Keyword::FlashSacrifice) && rules(keyword).grants_timing(keyword)
            })
            || state.object(id).is_some_and(|card| {
                crate::rules::cast_permissions(state)
                    .iter()
                    .any(|permission| {
                        permission.clread16_flash_alone() && permission.covers(state, player, card)
                    })
            }))
}

/// Whether a spell on the stack silences the players: none may cast spells or activate abilities that are not mana
/// abilities until it leaves (split second, CR 702.61). Mana abilities, special actions and triggers go on as usual.
pub(crate) fn split_second_on_stack(state: &GameState) -> bool {
    split_second_spell(state).is_some()
}

/// The first spell on the stack that silences the players ([`split_second_on_stack`]).
pub(crate) fn split_second_spell(state: &GameState) -> Option<ObjectId> {
    state.stack().iter().copied().find(|&id| {
        keywords_of(state, id)
            .into_iter()
            .any(|keyword| rules(keyword).silences_players(keyword))
    })
}

#[cfg(test)]
mod tests {
    //! Goal: every keyword the vocabulary declares has rules, the capabilities name exactly the keywords whose rules the engine runs, each keyword answers the hooks its row says and no others, and one function reads what an object has and one what a player has.
    use std::sync::Arc;

    use super::*;
    use crate::caps::caps;
    use crate::effects::Modification;
    use crate::fixtures::{creature, state};
    use crate::zones::Zone;
    use mtg_cards::CardDefinition;
    use mtg_cards::cost::Cost;
    use mtg_cards::keyword::GiftKind;
    use mtg_cards::refs::Selector;
    use mtg_cards::validate::used_primitives;
    use mtg_core::card::CardType;
    use rstest::rstest;

    /// One value of every keyword, parameters included.
    #[allow(clippy::too_many_lines)]
    fn every_keyword() -> Vec<Keyword> {
        let cost = || Cost::mana("{1}".parse().unwrap());
        vec![
            Keyword::Flash,
            Keyword::Flying,
            Keyword::Reach,
            Keyword::FirstStrike,
            Keyword::DoubleStrike,
            Keyword::Deathtouch,
            Keyword::Trample,
            Keyword::TrampleOverPlaneswalkers,
            Keyword::Lifelink,
            Keyword::Vigilance,
            Keyword::Haste,
            Keyword::Menace,
            Keyword::Defender,
            Keyword::Indestructible,
            Keyword::Hexproof,
            Keyword::Shroud,
            Keyword::HexproofFrom(Selector::default()),
            Keyword::Protection(Selector::default()),
            Keyword::ProtectionSparing {
                from: Selector::default(),
                spares: Selector::default(),
            },
            Keyword::Prowess,
            Keyword::Convoke,
            Keyword::Delve,
            Keyword::Cascade,
            Keyword::Storm,
            Keyword::Partner,
            Keyword::companion(mtg_cards::companion::DeckCondition::ExtraCards(20)),
            Keyword::BattleCry,
            Keyword::Fuse,
            Keyword::Ward(cost()),
            Keyword::Equip(cost()),
            Keyword::Fortify(cost()),
            Keyword::Reconfigure(cost()),
            Keyword::LivingWeapon,
            Keyword::Enchant(Selector::default()),
            Keyword::EnchantPlayer { opponent: false },
            Keyword::Cycling(cost()),
            Keyword::Kicker(cost()),
            Keyword::Multikicker(cost()),
            Keyword::Buyback(cost()),
            Keyword::Entwine(cost()),
            Keyword::Flashback(cost()),
            Keyword::Madness(cost()),
            Keyword::Miracle(cost()),
            Keyword::Dredge(3),
            Keyword::Morph(cost()),
            Keyword::Megamorph(cost()),
            Keyword::Disguise(cost()),
            Keyword::Suspend {
                time: 3,
                cost: cost(),
            },
            Keyword::Evoke(cost()),
            Keyword::Overload(cost()),
            Keyword::PartnerWith("Pir, Imaginative Rascal".into()),
            Keyword::Changeling,
            Keyword::Devoid,
            Keyword::Infect,
            Keyword::Myriad,
            Keyword::Crew(3),
            Keyword::Mutate(cost()),
            Keyword::Encore(cost()),
            Keyword::Squad(cost()),
            Keyword::Foretell(cost()),
            Keyword::Plot(cost()),
            Keyword::Daybound,
            Keyword::Nightbound,
            Keyword::Wither,
            Keyword::Toxic(1),
            Keyword::Fear,
            Keyword::Intimidate,
            Keyword::Landwalk(Selector::default()),
            Keyword::Skulk,
            Keyword::Shadow,
            Keyword::SplitSecond,
            Keyword::Undaunted,
            Keyword::PartnerGroup("Friends forever".into()),
            Keyword::DoctorsCompanion,
            Keyword::ChooseABackground,
            Keyword::Unearth(cost()),
            Keyword::Escape(cost()),
            Keyword::Rebound,
            Keyword::Paradigm,
            Keyword::Aftermath,
            Keyword::Dash(cost()),
            Keyword::Bestow(cost()),
            Keyword::Blitz(cost()),
            Keyword::Prowl(cost()),
            Keyword::Mayhem(cost()),
            Keyword::Disturb(cost()),
            Keyword::MoreThanMeetsTheEye(cost()),
            Keyword::Ninjutsu(cost()),
            Keyword::CommanderNinjutsu(cost()),
            Keyword::Echo(cost()),
            Keyword::CumulativeUpkeep(cost()),
            Keyword::CumulativeUpkeepActs {
                acts: Vec::new(),
                payable: None,
            },
            Keyword::Compleated,
            Keyword::Undying,
            Keyword::Persist,
            Keyword::Exalted,
            Keyword::Melee,
            Keyword::Mentor,
            Keyword::Dethrone,
            Keyword::Annihilator(mtg_cards::value::Amount::Fixed(2)),
            Keyword::Extort,
            Keyword::Evolve,
            Keyword::LevelUp(cost()),
            Keyword::Outlast(cost()),
            Keyword::AuraSwap(cost()),
            Keyword::Saddle(2),
            Keyword::Saddled,
            Keyword::Station,
            Keyword::Ravenous,
            Keyword::Riot,
            Keyword::Decayed,
            Keyword::JumpStart,
            Keyword::Retrace,
            Keyword::Embalm(cost()),
            Keyword::Eternalize(cost()),
            Keyword::Improvise,
            Keyword::Affinity(Selector::default()),
            Keyword::Typecycling {
                find: Selector::default(),
                cost: cost(),
            },
            Keyword::Fabricate(1),
            Keyword::Ascend,
            Keyword::Storied,
            Keyword::Vanishing(3),
            Keyword::Fading(3),
            Keyword::Backup {
                count: 1,
                abilities: vec![],
            },
            Keyword::Devour {
                counters: 2,
                of: Selector::default(),
            },
            Keyword::Casualty(2),
            Keyword::Bargain,
            Keyword::Conspire,
            Keyword::Offspring(cost()),
            Keyword::Demonstrate,
            Keyword::Hideaway(4),
            Keyword::Gift(GiftKind::Card),
            Keyword::ForMirrodin,
            Keyword::StartYourEngines,
            Keyword::JobSelect,
            Keyword::EquipTo {
                to: Box::default(),
                cost: cost(),
            },
            Keyword::CrewOnce(1),
            Keyword::Scavenge(cost()),
            Keyword::Transmute(cost()),
            Keyword::R110Transfigure(cost()),
            Keyword::Awaken {
                count: 3,
                cost: cost(),
            },
            Keyword::Prototype {
                cost: cost(),
                power: 2,
                toughness: 1,
            },
            Keyword::Assist,
            Keyword::Craft(cost()),
            Keyword::Gravestorm,
            Keyword::Sunburst,
            Keyword::Afterlife(2),
            Keyword::Horsemanship,
            Keyword::Phasing,
            Keyword::Spectacle(cost()),
            Keyword::Freerunning(cost()),
            Keyword::UmbraArmor,
            Keyword::Cipher,
            Keyword::Haunt,
            Keyword::Graft(2),
            Keyword::Afflict(2),
            Keyword::Replicate(cost()),
            Keyword::Renown(2),
            Keyword::Exploit,
            Keyword::Soulbond,
            Keyword::Emerge(cost()),
            Keyword::R6701EmergeFromArtifact(cost()),
            Keyword::Offering(Selector::default()),
            Keyword::Harmonize(cost()),
            Keyword::R116BeamMeUp(cost()),
            Keyword::ReadAhead,
            Keyword::Exert {
                once_per_turn: false,
            },
            Keyword::FlashSacrifice,
            Keyword::Recover(cost()),
            Keyword::Ripple(4),
            Keyword::Epic,
            Keyword::Banding,
            Keyword::BandsWithOther(Selector::default()),
            Keyword::SpaceSculptor,
            Keyword::Splice {
                onto: mtg_cards::keyword::SpliceOnto::Arcane,
                cost: cost(),
            },
            Keyword::Cleave {
                cost: cost(),
                spell: Box::new(mtg_cards::ability::Ability::Spell {
                    targets: Vec::new(),
                    effects: Vec::new(),
                }),
            },
            Keyword::Macro {
                name: "bushido".to_owned(),
                amount: 2,
            },
            Keyword::MacroX {
                name: "firebending".to_owned(),
                x: mtg_cards::value::Amount::Fixed(1),
            },
        ]
    }

    /// The keywords whose rules the engine runs, named as the capabilities name them.
    const RUN: &[&str] = &[
        "Keyword.Flash",
        "Keyword.Flying",
        "Keyword.Reach",
        "Keyword.FirstStrike",
        "Keyword.DoubleStrike",
        "Keyword.Deathtouch",
        "Keyword.Trample",
        "Keyword.TrampleOverPlaneswalkers",
        "Keyword.Lifelink",
        "Keyword.Vigilance",
        "Keyword.Haste",
        "Keyword.Menace",
        "Keyword.Defender",
        "Keyword.Indestructible",
        "Keyword.Hexproof",
        "Keyword.HexproofFrom",
        "Keyword.Shroud",
        "Keyword.Protection",
        "Keyword.ProtectionSparing",
        "Keyword.Prowess",
        "Keyword.BattleCry",
        "Keyword.Ward",
        "Keyword.Enchant",
        "Keyword.EnchantPlayer",
        "Keyword.Equip",
        "Keyword.Fortify",
        "Keyword.Reconfigure",
        "Keyword.LivingWeapon",
        "Keyword.Kicker",
        "Keyword.Multikicker",
        "Keyword.Buyback",
        "Keyword.Entwine",
        "Keyword.Flashback",
        "Keyword.Evoke",
        "Keyword.Overload",
        "Keyword.Cycling",
        "Keyword.Cascade",
        "Keyword.Storm",
        "Keyword.Convoke",
        "Keyword.Delve",
        "Keyword.Madness",
        "Keyword.Miracle",
        "Keyword.Dredge",
        "Keyword.Suspend",
        "Keyword.Foretell",
        "Keyword.Plot",
        "Keyword.Morph",
        "Keyword.Megamorph",
        "Keyword.Disguise",
        "Keyword.Daybound",
        "Keyword.Nightbound",
        "Keyword.Fuse",
        "Keyword.Crew",
        "Keyword.Changeling",
        "Keyword.Devoid",
        "Keyword.Infect",
        "Keyword.Wither",
        "Keyword.Toxic",
        "Keyword.Fear",
        "Keyword.Intimidate",
        "Keyword.Landwalk",
        "Keyword.Skulk",
        "Keyword.Shadow",
        "Keyword.Partner",
        "Keyword.PartnerWith",
        "Keyword.PartnerGroup",
        "Keyword.Companion",
        "Keyword.DoctorsCompanion",
        "Keyword.ChooseABackground",
        "Keyword.Unearth",
        "Keyword.Escape",
        "Keyword.Rebound",
        "Keyword.Paradigm",
        "Keyword.Aftermath",
        "Keyword.Dash",
        "Keyword.Bestow",
        "Keyword.Mutate",
        "Keyword.Blitz",
        "Keyword.Prowl",
        "Keyword.Mayhem",
        "Keyword.Disturb",
        "Keyword.MoreThanMeetsTheEye",
        "Keyword.Ninjutsu",
        "Keyword.CommanderNinjutsu",
        "Keyword.Echo",
        "Keyword.CumulativeUpkeep",
        "Keyword.CumulativeUpkeepActs",
        "Keyword.Compleated",
        "Keyword.Undying",
        "Keyword.Persist",
        "Keyword.Exalted",
        "Keyword.Melee",
        "Keyword.Mentor",
        "Keyword.Dethrone",
        "Keyword.Annihilator",
        "Keyword.Extort",
        "Keyword.Evolve",
        "Keyword.Vanishing",
        "Keyword.Fading",
        "Keyword.Backup",
        "Keyword.Devour",
        "Keyword.Casualty",
        "Keyword.Bargain",
        "Keyword.Conspire",
        "Keyword.Offspring",
        "Keyword.Demonstrate",
        "Keyword.Hideaway",
        "Keyword.Gift",
        "Keyword.LevelUp",
        "Keyword.Outlast",
        "Keyword.AuraSwap",
        "Keyword.Saddle",
        "Keyword.Saddled",
        "Keyword.Exert",
        "Keyword.FlashSacrifice",
        "Keyword.Recover",
        "Keyword.Ripple",
        "Keyword.Epic",
        "Keyword.Banding",
        "Keyword.BandsWithOther",
        "Keyword.SpaceSculptor",
        "Keyword.Splice",
        "Keyword.Cleave",
        "Keyword.Macro",
        "Keyword.MacroX",
        "Keyword.Station",
        "Keyword.Myriad",
        "Keyword.Squad",
        "Keyword.Ravenous",
        "Keyword.Riot",
        "Keyword.Decayed",
        "Keyword.JumpStart",
        "Keyword.Retrace",
        "Keyword.Embalm",
        "Keyword.Eternalize",
        "Keyword.Improvise",
        "Keyword.Affinity",
        "Keyword.Typecycling",
        "Keyword.Fabricate",
        "Keyword.Ascend",
        "Keyword.Storied",
        "Keyword.ForMirrodin",
        "Keyword.StartYourEngines",
        "Keyword.JobSelect",
        "Keyword.EquipTo",
        "Keyword.CrewOnce",
        "Keyword.Encore",
        "Keyword.Scavenge",
        "Keyword.Transmute",
        "Keyword.R110Transfigure",
        "Keyword.Awaken",
        "Keyword.Assist",
        "Keyword.Craft",
        "Keyword.Prototype",
        "Keyword.Gravestorm",
        "Keyword.Sunburst",
        "Keyword.Afterlife",
        "Keyword.Horsemanship",
        "Keyword.Phasing",
        "Keyword.Spectacle",
        "Keyword.Freerunning",
        "Keyword.UmbraArmor",
        "Keyword.Cipher",
        "Keyword.Haunt",
        "Keyword.Graft",
        "Keyword.Afflict",
        "Keyword.Replicate",
        "Keyword.Renown",
        "Keyword.Exploit",
        "Keyword.Soulbond",
        "Keyword.Emerge",
        "Keyword.R6701EmergeFromArtifact",
        "Keyword.Offering",
        "Keyword.Harmonize",
        "Keyword.R116BeamMeUp",
        "Keyword.ReadAhead",
        "Keyword.SplitSecond",
        "Keyword.Undaunted",
    ];

    /// What a keyword answers to each hook that does not need a game.
    // One flag per hook, named after it, so a row of the table reads as the hooks it sets.
    #[allow(clippy::struct_excessive_bools)]
    #[derive(Debug, PartialEq, Eq)]
    struct Hooks {
        answers_flying: bool,
        min_blockers: usize,
        forbids_attacking: bool,
        ignores_sickness: bool,
        attacks_untapped: bool,
        indestructible: bool,
        shields_player: bool,
        damage: DamageRules,
        timing: bool,
        silences: bool,
        abilities: usize,
    }

    impl Hooks {
        /// A keyword that changes nothing.
        fn none() -> Hooks {
            Hooks {
                answers_flying: false,
                min_blockers: 1,
                forbids_attacking: false,
                ignores_sickness: false,
                attacks_untapped: false,
                indestructible: false,
                shields_player: false,
                damage: DamageRules::default(),
                timing: false,
                silences: false,
                abilities: 0,
            }
        }

        fn of(keyword: &Keyword) -> Hooks {
            let rules = rules(keyword);
            Hooks {
                answers_flying: rules.answers_evasion(keyword, &Keyword::Flying),
                min_blockers: rules.min_blockers(keyword),
                forbids_attacking: rules.forbids_attacking(keyword),
                ignores_sickness: rules.ignores_summoning_sickness(keyword),
                attacks_untapped: rules.attacks_untapped(keyword),
                indestructible: rules.is_indestructible(keyword),
                shields_player: rules.restricts_player_targeting(
                    &GameState::from_setup(&crate::fixtures::setup(
                        vec![Vec::new(); 2],
                        vec![Vec::new(); 2],
                    ))
                    .unwrap(),
                    keyword,
                    PlayerId(0),
                    PlayerId(1),
                ),
                damage: rules.modifies_damage(keyword),
                timing: rules.grants_timing(keyword),
                silences: rules.silences_players(keyword),
                abilities: rules.adds_abilities(keyword).len(),
            }
        }
    }

    fn damage(f: impl FnOnce(&mut DamageRules)) -> DamageRules {
        let mut rules = DamageRules::default();
        f(&mut rules);
        rules
    }

    #[test]
    fn the_list_has_every_keyword_the_vocabulary_names() {
        let names: Vec<&str> = every_keyword().iter().map(Keyword::name).collect();
        assert_eq!(names, Keyword::NAMES);
    }

    #[rstest]
    #[case::flash(Keyword::Flash, Hooks { timing: true, ..Hooks::none() })]
    #[case::split_second(Keyword::SplitSecond, Hooks { silences: true, ..Hooks::none() })]
    #[case::undaunted(Keyword::Undaunted, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::flying(Keyword::Flying, Hooks { answers_flying: true, ..Hooks::none() })]
    #[case::reach(Keyword::Reach, Hooks { answers_flying: true, ..Hooks::none() })]
    #[case::menace(Keyword::Menace, Hooks { min_blockers: 2, ..Hooks::none() })]
    #[case::defender(Keyword::Defender, Hooks { forbids_attacking: true, ..Hooks::none() })]
    #[case::haste(Keyword::Haste, Hooks { ignores_sickness: true, ..Hooks::none() })]
    #[case::vigilance(Keyword::Vigilance, Hooks { attacks_untapped: true, ..Hooks::none() })]
    #[case::indestructible(Keyword::Indestructible, Hooks { indestructible: true, ..Hooks::none() })]
    #[case::hexproof(Keyword::Hexproof, Hooks { shields_player: true, ..Hooks::none() })]
    #[case::shroud(Keyword::Shroud, Hooks { shields_player: true, ..Hooks::none() })]
    #[case::hexproof_from(Keyword::HexproofFrom(Selector::default()), Hooks::none())]
    #[case::protection(Keyword::Protection(Selector::default()), Hooks::none())]
    #[case::first_strike(Keyword::FirstStrike, Hooks { damage: damage(|d| d.first_strike = true), ..Hooks::none() })]
    #[case::double_strike(Keyword::DoubleStrike, Hooks { damage: damage(|d| d.double_strike = true), ..Hooks::none() })]
    #[case::deathtouch(Keyword::Deathtouch, Hooks { damage: damage(|d| d.deathtouch = true), ..Hooks::none() })]
    #[case::trample(Keyword::Trample, Hooks { damage: damage(|d| d.trample = true), ..Hooks::none() })]
    #[case::trample_over_planeswalkers(Keyword::TrampleOverPlaneswalkers, Hooks { damage: damage(|d| { d.trample = true; d.over_planeswalkers = true; }), ..Hooks::none() })]
    #[case::lifelink(Keyword::Lifelink, Hooks { damage: damage(|d| d.lifelink = true), ..Hooks::none() })]
    #[case::prowess(Keyword::Prowess, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::battle_cry(Keyword::BattleCry, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::ward(Keyword::Ward(Cost::mana("{2}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::enchant(Keyword::Enchant(Selector::default()), Hooks::none())]
    #[case::enchant_player(Keyword::EnchantPlayer { opponent: true }, Hooks::none())]
    #[case::equip(Keyword::Equip(Cost::mana("{1}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::fortify(Keyword::Fortify(Cost::mana("{3}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::reconfigure(Keyword::Reconfigure(Cost::mana("{2}".parse().unwrap())), Hooks { abilities: 3, ..Hooks::none() })]
    #[case::living_weapon(Keyword::LivingWeapon, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::crew(Keyword::Crew(3), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::crew_once(Keyword::CrewOnce(1), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::saddle(Keyword::Saddle(2), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::saddled(Keyword::Saddled, Hooks::none())]
    #[case::station(Keyword::Station, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::level_up(Keyword::LevelUp(Cost::mana("{1}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::outlast(Keyword::Outlast(Cost::mana("{1}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::aura_swap(Keyword::AuraSwap(Cost::mana("{2}{U}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::evoke(Keyword::Evoke(Cost::mana("{2}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::flashback(Keyword::Flashback(Cost::mana("{2}".parse().unwrap())), Hooks::none())]
    #[case::overload(Keyword::Overload(Cost::mana("{2}".parse().unwrap())), Hooks::none())]
    #[case::cascade(Keyword::Cascade, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::storm(Keyword::Storm, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::madness(Keyword::Madness(Cost::mana("{R}".parse().unwrap())), Hooks { abilities: 2, ..Hooks::none() })]
    #[case::miracle(Keyword::Miracle(Cost::mana("{W}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::dredge(Keyword::Dredge(3), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::changeling(Keyword::Changeling, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::devoid(Keyword::Devoid, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::partner(Keyword::Partner, Hooks::none())]
    #[case::partner_with(Keyword::PartnerWith("Pir, Imaginative Rascal".into()), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::partner_group(Keyword::PartnerGroup("Friends forever".into()), Hooks::none())]
    #[case::doctors_companion(Keyword::DoctorsCompanion, Hooks::none())]
    #[case::choose_a_background(Keyword::ChooseABackground, Hooks::none())]
    #[case::unearth(Keyword::Unearth(Cost::mana("{B}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::escape(Keyword::Escape(Cost::mana("{B}".parse().unwrap())), Hooks::none())]
    #[case::rebound(Keyword::Rebound, Hooks::none())]
    #[case::paradigm(Keyword::Paradigm, Hooks::none())]
    #[case::aftermath(Keyword::Aftermath, Hooks::none())]
    #[case::bestow(Keyword::Bestow(Cost::mana("{3}{G}".parse().unwrap())), Hooks::none())]
    #[case::dash(Keyword::Dash(Cost::mana("{1}{R}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::blitz(Keyword::Blitz(Cost::mana("{1}{R}".parse().unwrap())), Hooks { abilities: 2, ..Hooks::none() })]
    #[case::prowl(Keyword::Prowl(Cost::mana("{1}{B}".parse().unwrap())), Hooks::none())]
    #[case::mayhem(Keyword::Mayhem(Cost::mana("{1}{B}".parse().unwrap())), Hooks::none())]
    #[case::disturb(Keyword::Disturb(Cost::mana("{2}{W}".parse().unwrap())), Hooks::none())]
    #[case::encore(Keyword::Encore(Cost::mana("{2}{W}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::ninjutsu(Keyword::Ninjutsu(Cost::mana("{1}{U}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::r5511_commander_ninjutsu(Keyword::CommanderNinjutsu(Cost::mana("{U}{B}".parse().unwrap())), Hooks { abilities: 2, ..Hooks::none() })]
    #[case::echo(Keyword::Echo(Cost::mana("{2}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::cumulative_upkeep(Keyword::CumulativeUpkeep(Cost::mana("{1}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::undying(Keyword::Undying, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::persist(Keyword::Persist, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::exalted(Keyword::Exalted, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::melee(Keyword::Melee, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::mentor(Keyword::Mentor, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::dethrone(Keyword::Dethrone, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::umbra_armor(Keyword::UmbraArmor, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::cipher(Keyword::Cipher, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::haunt(Keyword::Haunt, Hooks { abilities: 2, ..Hooks::none() })]
    #[case::flash_sacrifice(Keyword::FlashSacrifice, Hooks { timing: true, abilities: 1, ..Hooks::none() })]
    #[case::recover(Keyword::Recover(Cost::mana("{R}{R}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::ripple(Keyword::Ripple(4), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::epic(Keyword::Epic, Hooks::none())]
    #[case::banding(Keyword::Banding, Hooks::none())]
    #[case::space_sculptor(Keyword::SpaceSculptor, Hooks::none())]
    #[case::splice(Keyword::Splice { onto: mtg_cards::keyword::SpliceOnto::Arcane, cost: Cost::mana("{1}{R}".parse().unwrap()) }, Hooks::none())]
    #[case::graft(Keyword::Graft(2), Hooks { abilities: 2, ..Hooks::none() })]
    #[case::afflict(Keyword::Afflict(2), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::replicate(Keyword::Replicate(Cost::mana("{2}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::renown(Keyword::Renown(2), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::exploit(Keyword::Exploit, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::soulbond(Keyword::Soulbond, Hooks { abilities: 2, ..Hooks::none() })]
    #[case::emerge(Keyword::Emerge(Cost::mana("{5}{U}{U}".parse().unwrap())), Hooks::none())]
    #[case::r301_offering(Keyword::Offering(Selector::default()), Hooks::none())]
    #[case::harmonize(Keyword::Harmonize(Cost::mana("{4}{R}".parse().unwrap())), Hooks::none())]
    #[case::r116_beam_me_up(Keyword::R116BeamMeUp(Cost::mana("{3}{G}".parse().unwrap())), Hooks::none())]
    #[case::read_ahead(Keyword::ReadAhead, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::annihilator(Keyword::Annihilator(mtg_cards::value::Amount::Fixed(2)), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::macro_keyword(Keyword::Macro { name: "bushido".to_owned(), amount: 2 }, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::extort(Keyword::Extort, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::evolve(Keyword::Evolve, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::vanishing(Keyword::Vanishing(3), Hooks { abilities: 3, ..Hooks::none() })]
    #[case::fading(Keyword::Fading(3), Hooks { abilities: 2, ..Hooks::none() })]
    #[case::backup(Keyword::Backup { count: 1, abilities: vec![] }, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::devour(Keyword::Devour { counters: 2, of: Selector::default() }, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::casualty(Keyword::Casualty(2), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::bargain(Keyword::Bargain, Hooks::none())]
    #[case::conspire(Keyword::Conspire, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::demonstrate(Keyword::Demonstrate, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::hideaway(Keyword::Hideaway(4), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::gift(Keyword::Gift(GiftKind::Card), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::offspring(Keyword::Offspring(Cost::mana("{2}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::myriad(Keyword::Myriad, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::squad(Keyword::Squad(Cost::mana("{2}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::ravenous(Keyword::Ravenous, Hooks { abilities: 2, ..Hooks::none() })]
    #[case::riot(Keyword::Riot, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::decayed(Keyword::Decayed, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::fabricate(Keyword::Fabricate(2), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::ascend(Keyword::Ascend, Hooks::none())]
    #[case::storied(Keyword::Storied, Hooks::none())]
    #[case::start_your_engines(Keyword::StartYourEngines, Hooks::none())]
    #[case::for_mirrodin(Keyword::ForMirrodin, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::job_select(Keyword::JobSelect, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::equip_to(Keyword::EquipTo { to: Box::default(), cost: Cost::mana("{1}".parse().unwrap()) }, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::scavenge(Keyword::Scavenge(Cost::mana("{2}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::transmute(Keyword::Transmute(Cost::mana("{2}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::gravestorm(Keyword::Gravestorm, Hooks { abilities: 1, ..Hooks::none() })]
    #[case::sunburst(Keyword::Sunburst, Hooks { abilities: 2, ..Hooks::none() })]
    #[case::afterlife(Keyword::Afterlife(2), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::horsemanship(Keyword::Horsemanship, Hooks::none())]
    #[case::phasing(Keyword::Phasing, Hooks::none())]
    #[case::spectacle(Keyword::Spectacle(Cost::mana("{1}{B}".parse().unwrap())), Hooks::none())]
    #[case::freerunning(Keyword::Freerunning(Cost::mana("{1}{B}".parse().unwrap())), Hooks::none())]
    #[case::assist(Keyword::Assist, Hooks::none())]
    #[case::craft(Keyword::Craft(Cost::mana("{2}{B}".parse().unwrap())), Hooks { abilities: 1, ..Hooks::none() })]
    #[case::prototype(Keyword::Prototype { cost: Cost::mana("{1}{U}{U}".parse().unwrap()), power: 2, toughness: 1 }, Hooks::none())]
    #[case::suspend(Keyword::Suspend { time: 2, cost: Cost::mana("{R}".parse().unwrap()) }, Hooks { abilities: 2, ..Hooks::none() })]
    fn a_keyword_answers_the_hooks_of_its_row(#[case] keyword: Keyword, #[case] row: Hooks) {
        assert_eq!(Hooks::of(&keyword), row);
    }

    #[test]
    fn only_the_cost_keywords_add_a_cost_and_only_multikicker_squad_and_replicate_repeat() {
        let given: Vec<(&str, bool, OptionalKind)> = every_keyword()
            .iter()
            .filter_map(|keyword| {
                let extra = rules(keyword).additional_cost(keyword)?;
                Some((extra.name, extra.repeatable, extra.kind))
            })
            .collect();
        assert_eq!(
            given,
            [
                ("Kicker", false, OptionalKind::Kicker),
                ("Multikicker", true, OptionalKind::Kicker),
                ("Buyback", false, OptionalKind::Buyback),
                ("Entwine", false, OptionalKind::Entwine),
                ("Squad", true, OptionalKind::Repeated),
                ("Casualty", false, OptionalKind::Additional),
                ("Bargain", false, OptionalKind::Additional),
                ("Conspire", false, OptionalKind::Additional),
                ("Offspring", false, OptionalKind::Additional),
                ("Gift a card", false, OptionalKind::Gift),
                ("Replicate", true, OptionalKind::Repeated),
            ]
        );
    }

    #[test]
    fn every_other_keyword_changes_nothing() {
        for keyword in every_keyword() {
            if RUN.contains(&format!("Keyword.{}", name_of_variant(&keyword)).as_str()) {
                continue;
            }
            assert_eq!(Hooks::of(&keyword), Hooks::none(), "{keyword:?}");
        }
    }

    /// The variant name a capability uses (`FirstStrike`), which is the debug text up to its parameters.
    fn name_of_variant(keyword: &Keyword) -> String {
        let text = format!("{keyword:?}");
        text.split(['(', ' ', '{']).next().unwrap_or("").to_owned()
    }

    #[test]
    fn the_capabilities_name_exactly_the_keywords_whose_rules_run() {
        let caps = caps();
        let claimed: Vec<String> = every_keyword()
            .into_iter()
            .flat_map(|keyword| used_primitives(&Ability::Keyword(keyword)))
            .filter(|name| name.starts_with("Keyword.") && caps.runs(name))
            .collect();
        let mut want: Vec<String> = RUN.iter().map(|name| (*name).to_owned()).collect();
        want.sort();
        let mut claimed = claimed;
        claimed.sort();
        assert_eq!(claimed, want);
    }

    #[test]
    fn the_run_list_names_a_keyword_variant_once_each() {
        let variants: Vec<String> = every_keyword().iter().map(name_of_variant).collect();
        let mut seen = Vec::new();
        for name in RUN.iter().copied() {
            let variant = name.strip_prefix("Keyword.").unwrap_or(name);
            assert!(variants.iter().any(|known| known == variant), "{name}");
            assert!(!seen.contains(&name), "{name} is listed twice");
            seen.push(name);
        }
    }

    fn holder(keywords: &[Keyword]) -> Arc<CardDefinition> {
        let mut card = CardDefinition::new("Holder")
            .with_type(CardType::Creature)
            .with_power_toughness(2, 2);
        for keyword in keywords {
            card = card.with_rules(Ability::Keyword(keyword.clone()));
        }
        Arc::new(card)
    }

    #[test]
    fn one_function_lists_what_a_card_prints_in_the_order_of_its_rules() {
        let game = state(
            vec![vec![], vec![]],
            vec![
                vec![
                    holder(&[Keyword::Haste, Keyword::Flying, Keyword::Trample]),
                    creature("Plain", 1, 1),
                ],
                vec![],
            ],
        );
        let [held, plain] = [0, 1].map(|at| game.zone(Zone::Battlefield)[at]);
        assert_eq!(
            keywords_of(&game, held),
            [&Keyword::Haste, &Keyword::Flying, &Keyword::Trample]
        );
        assert!(has_keyword(&game, held, &Keyword::Flying));
        assert!(!has_keyword(&game, held, &Keyword::Reach));
        assert_eq!(keywords_of(&game, plain).len(), 0);
        assert_eq!(keywords_of(&game, ObjectId(u64::MAX)).len(), 0);
    }

    #[test]
    fn one_function_lists_the_keywords_a_player_has() {
        let mut setup = crate::fixtures::setup(vec![vec![], vec![]], vec![vec![], vec![]]);
        setup.players[1].keywords = vec![Keyword::Hexproof];
        let game = GameState::from_setup(&setup).unwrap();
        assert_eq!(player_keywords(&game, PlayerId(1)), [&Keyword::Hexproof]);
        assert_eq!(player_keywords(&game, PlayerId(0)).len(), 0);
        assert_eq!(player_keywords(&game, PlayerId(9)).len(), 0);
        assert!(protects_player(&game, PlayerId(1), PlayerId(0)));
        assert!(!protects_player(&game, PlayerId(1), PlayerId(1)));
        assert!(!protects_player(&game, PlayerId(0), PlayerId(1)));
    }

    #[test]
    fn the_helpers_combine_the_keywords_of_one_object() {
        let game = state(
            vec![vec![], vec![]],
            vec![
                vec![
                    holder(&[Keyword::FirstStrike, Keyword::Lifelink, Keyword::Menace]),
                    holder(&[Keyword::Menace, Keyword::Defender, Keyword::Indestructible]),
                    creature("Plain", 1, 1),
                ],
                vec![],
            ],
        );
        let [mixed, wall, plain] = [0, 1, 2].map(|at| game.zone(Zone::Battlefield)[at]);
        assert_eq!(
            damage_rules(&game, mixed),
            damage(|d| {
                d.first_strike = true;
                d.lifelink = true;
            })
        );
        assert_eq!(damage_rules(&game, plain), DamageRules::default());
        assert_eq!(
            (min_blockers(&game, mixed), min_blockers(&game, plain)),
            (2, 1)
        );
        assert!(forbids_attacking(&game, wall) && !forbids_attacking(&game, mixed));
        assert!(is_indestructible(&game, wall) && !is_indestructible(&game, mixed));
        assert!(!attacks_untapped(&game, wall));
    }

    #[rstest]
    #[case::first_strike_alone(damage(|d| d.first_strike = true), true)]
    #[case::double_strike(damage(|d| d.double_strike = true), true)]
    #[case::both(damage(|d| { d.first_strike = true; d.double_strike = true; }), true)]
    #[case::neither(DamageRules::default(), false)]
    #[case::deathtouch_only(damage(|d| d.deathtouch = true), false)]
    fn a_creature_strikes_first_when_its_keywords_say_so(
        #[case] rules: DamageRules,
        #[case] first: bool,
    ) {
        assert_eq!(rules.strikes_first(), first);
    }

    fn grant(game: &mut GameState, id: ObjectId, keyword: Keyword, timestamp: u64) {
        use crate::effects::{ContinuousEffect, Duration, Selector};
        use crate::events::Event;
        use crate::fold::apply_event;
        use mtg_core::ids::EffectId;
        let effect = ContinuousEffect::new(
            EffectId(timestamp),
            Selector::objects(game, [id]),
            Modification::AddKeyword(keyword),
            Duration::UntilEndOfTurn,
            timestamp,
        );
        apply_event(
            game,
            &Event::EffectCreated {
                effect: effect.into(),
            },
        )
        .unwrap();
    }

    fn board() -> (GameState, ObjectId, ObjectId) {
        let game = state(
            vec![vec![creature("Idle", 1, 1)], vec![]],
            vec![
                vec![holder(&[Keyword::Haste]), creature("Plain", 1, 1)],
                vec![],
            ],
        );
        let [held, plain] = [0, 1].map(|at| game.zone(Zone::Battlefield)[at]);
        (game, held, plain)
    }

    #[test]
    fn granted_keywords_follow_the_printed_ones_in_timestamp_order_and_are_not_listed_twice() {
        let (mut game, held, plain) = board();
        // Stored out of order on purpose: the order is the timestamps', not the order of creation events.
        grant(&mut game, held, Keyword::Trample, 9);
        grant(&mut game, held, Keyword::Flying, 4);
        grant(&mut game, held, Keyword::Haste, 6);
        grant(&mut game, plain, Keyword::Flying, 5);
        assert_eq!(
            keywords_of(&game, held),
            [&Keyword::Haste, &Keyword::Flying, &Keyword::Trample],
            "printed first, then granted by timestamp; haste is not listed again"
        );
        assert_eq!(keywords_of(&game, plain), [&Keyword::Flying]);
        assert!(has_keyword(&game, plain, &Keyword::Flying));
        assert!(!has_keyword(&game, plain, &Keyword::Trample));
    }

    #[test]
    fn a_granted_keyword_reaches_every_reader_the_printed_one_does() {
        let (mut game, _, plain) = board();
        for (keyword, timestamp) in [
            (Keyword::FirstStrike, 1),
            (Keyword::Defender, 2),
            (Keyword::Indestructible, 3),
            (Keyword::Menace, 4),
            (Keyword::Vigilance, 5),
        ] {
            grant(&mut game, plain, keyword, timestamp);
        }
        assert!(damage_rules(&game, plain).first_strike);
        assert!(forbids_attacking(&game, plain));
        assert!(is_indestructible(&game, plain));
        assert_eq!(min_blockers(&game, plain), 2);
        assert!(attacks_untapped(&game, plain));
    }

    #[test]
    fn granted_haste_excuses_summoning_sickness() {
        let (mut game, _, plain) = board();
        if let Some(permanent) = game
            .objects
            .get_mut(&plain)
            .and_then(|o| o.permanent.as_mut())
        {
            permanent.summoning_sick = true;
        }
        assert!(summoning_sick(&game, plain));
        grant(&mut game, plain, Keyword::Haste, 1);
        assert!(!summoning_sick(&game, plain));
    }

    #[test]
    fn a_granted_keyword_belongs_to_the_object_named_while_the_effect_lasts() {
        let (mut game, held, plain) = board();
        let idle = game.zone(Zone::Hand(PlayerId(0)))[0];
        grant(&mut game, plain, Keyword::Flying, 1);
        assert_eq!(
            keywords_of(&game, held),
            [&Keyword::Haste],
            "another permanent"
        );
        // A card named in a hand has the keyword too ("it becomes foretold").
        grant(&mut game, idle, Keyword::Flying, 2);
        assert_eq!(keywords_of(&game, idle), [&Keyword::Flying]);
        // A new object does not keep what the old one was given (CR 400.7).
        game.objects.get_mut(&plain).unwrap().counter += 1;
        // The test changed the object without an event, so the layers are asked again.
        game.layers.reset();
        assert_eq!(keywords_of(&game, plain).len(), 0);
    }
}
