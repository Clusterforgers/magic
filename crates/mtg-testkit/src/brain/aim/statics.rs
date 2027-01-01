//! What continuous changes, rules of the game and replacements do to what an aim is at.

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{CombatQuirk, GameRule, Modification, Prohibited};
use mtg_cards::refs::Selector;
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen};
use mtg_core::card::CardType;

use super::reader::{Reader, Whose, size};

/// What stealing the target is worth against it.
const STOLEN: f64 = -20.0;

/// What having `keyword` is worth to a permanent, below 0 for a drawback.
pub(super) fn keyword_worth(keyword: &Keyword) -> f64 {
    match keyword {
        Keyword::Decayed | Keyword::Echo(_) | Keyword::Phasing => -3.0,
        Keyword::Defender
        | Keyword::CumulativeUpkeep(_)
        | Keyword::CumulativeUpkeepActs { .. }
        | Keyword::Vanishing(_)
        | Keyword::Fading(_) => -4.0,
        Keyword::Devoid | Keyword::Changeling | Keyword::Flash | Keyword::Saddled => 0.0,
        Keyword::Indestructible | Keyword::DoubleStrike => 4.0,
        _ => 2.5,
    }
}

/// The power and toughness a creature has before it is changed, for effects that set them.
const USUAL: f64 = 2.5;

impl<'a> Reader<'a> {
    /// Counts the changes `mods` make to what belongs to `whose`.
    pub(super) fn mods(&mut self, whose: Whose, mods: &'a [Modification]) {
        // What a permanent that loses its abilities gets back is little beside them.
        let stripped = mods.iter().any(|change| {
            matches!(
                change,
                Modification::LoseAbilities | Modification::LoseAbilitiesExceptMana
            )
        });
        for change in mods {
            let share = match change {
                Modification::GrantAbility(_) if stripped => 0.4,
                _ => 1.0,
            };
            self.within(|place| place.share *= share, |r| r.change(whose, change));
        }
        // A noncreature permanent made a creature gains a body whatever its size.
        let animated = !self.creature
            && mods.iter().any(|m| match m {
                Modification::AddType(kind) => *kind == CardType::Creature,
                Modification::SetTypes(kinds) => kinds.contains(&CardType::Creature),
                _ => false,
            });
        if animated {
            self.count(whose, 6.0);
        }
    }

    /// Counts one change to what belongs to `whose`.
    fn change(&mut self, whose: Whose, change: &'a Modification) {
        let worth = match change {
            Modification::ModifyPT { power, toughness } => {
                self.count(whose, size(power));
                let toughness = size(toughness);
                // Losing much toughness kills.
                if toughness <= -2.0 {
                    2.0 * toughness
                } else {
                    toughness
                }
            }
            Modification::SetPT { power, toughness } => match (fixed(power), fixed(toughness)) {
                (Some(power), Some(toughness)) => match power + toughness - 2.0 * USUAL {
                    // About the size it was.
                    near if near.abs() <= 1.0 => 0.0,
                    worth => worth,
                },
                _ => 0.0,
            },
            Modification::SetPower(amount) | Modification::SetToughness(amount) => {
                fixed(amount).map_or(0.0, |n| n - USUAL)
            }
            Modification::AddKeyword(keyword)
            | Modification::LockKeyword(keyword)
            | Modification::R6601KeywordX { keyword, .. } => keyword_worth(keyword),
            Modification::RemoveKeyword(keyword) => -keyword_worth(keyword),
            Modification::RemoveKeywordKind(_) => -2.0,
            Modification::KeywordsOf { .. }
            | Modification::GainAbilitiesOf(_)
            | Modification::GainAbilitiesOfOnceEachTurn(_)
            | Modification::R111GainNonManaAbilitiesOf(_)
            | Modification::Ce7GainNonLoyaltyAbilitiesOf(_)
            | Modification::P160GainLoyaltyAbilitiesOf(_)
            | Modification::R6702GainActivatedAndTriggeredOf(_)
            | Modification::AddProtectionFromChosenColor
            | Modification::AddProtectionFromChosenCardType
            | Modification::CantBeBlockedBy(_)
            | Modification::R6001AddChosenAbilities
            | Modification::MinBlockers(_) => 3.0,
            Modification::CantBeBlocked => 4.0,
            Modification::CantBeBlockedUnlessAttackingOwner
            | Modification::BlocksAdditional(_)
            | Modification::BlocksAdditionalPer(_)
            | Modification::MaxBlockers(_) => 2.0,
            Modification::CantAttack
            | Modification::DoesntUntap
            | Modification::Goaded
            | Modification::RemoveType(CardType::Creature) => -6.0,
            // Outside a duel a creature that can't attack one player still attacks everyone else.
            Modification::LoseAbilities
            | Modification::LoseAbilitiesExceptMana
            | Modification::CantAttackYou(_)
            | Modification::CantAttackOwner(_)
            | Modification::R6601CantAttackPlayers(_) => -5.0,
            Modification::CantBlock => -2.2,
            Modification::CanBlockOnly(_) | Modification::CantBeTurnedFaceUp => -1.0,
            Modification::SetTypes(kinds)
                if self.creature && !kinds.contains(&CardType::Creature) =>
            {
                -7.0
            }
            Modification::SetController(to) => match (whose, self.whose(to)) {
                (Whose::Theirs, Whose::Theirs) => 0.0,
                (Whose::Theirs, _) => STOLEN,
                (_, Whose::Theirs) => {
                    self.count(Whose::Theirs, 10.0);
                    return;
                }
                _ => 0.0,
            },
            Modification::GrantAbility(ability) => {
                self.granted(whose, ability);
                return;
            }
            _ => 0.0,
        };
        self.count(whose, worth);
    }

    /// Counts what having `ability` is worth to what belongs to `whose`: the ability is read as its own, so "you" is its
    /// controller.
    fn granted(&mut self, whose: Whose, ability: &'a Ability) {
        if whose != Whose::Theirs {
            return;
        }
        if let Ability::Keyword(keyword) = ability {
            self.count(whose, keyword_worth(keyword));
            return;
        }
        // An ability its player uses at will helps; a trigger or a restriction does what it says.
        if matches!(ability, Ability::Activated { .. } | Ability::Loyalty { .. }) {
            self.count(whose, 3.0);
            return;
        }
        let before = (self.good, self.bad);
        self.within(
            |place| {
                place.you = Whose::Theirs;
                place.this = Whose::Theirs;
                place.marked = false;
            },
            |r| r.ability(ability),
        );
        let silent = (self.good - before.0).abs() + (self.bad - before.1).abs() < 1e-9;
        if silent && matches!(ability, Ability::Triggered { .. }) {
            self.count(whose, 1.5);
        }
    }

    /// Counts what `rule` does to the target's side.
    pub(super) fn rule(&mut self, rule: &GameRule) {
        let (whose, worth) = match rule {
            GameRule::MustAttack(who) => (self.whose(who), -1.7),
            GameRule::MustBlock(who) | GameRule::MustBlockAttacker { who, .. } => {
                // Creatures made to block the target: an attacker that lures its blockers.
                if let GameRule::MustBlockAttacker { attacker, .. } = rule
                    && self.whose(who) != Whose::Theirs
                {
                    (self.whose(attacker), 3.0)
                } else {
                    (self.whose(who), -3.0)
                }
            }
            GameRule::MustAttackPlayers { who, players }
            | GameRule::R6702MustAttackOneOf { who, players } => {
                match (self.whose(who), self.whose(players)) {
                    (_, Whose::Theirs) => (Whose::Theirs, -4.0),
                    (who, _) => (who, -3.0),
                }
            }
            GameRule::MustAttackAt { at, .. } => (self.whose(at), -4.0),
            GameRule::MustAttackWithOne { who, .. }
            | GameRule::CantGainLife(who)
            | GameRule::CantDraw(who)
            | GameRule::CantSearch(who)
            | GameRule::SkipDrawStep(who)
            | GameRule::RevealHand(who)
            | GameRule::SkipExtraTurns(who)
            | GameRule::FlipOrStayTapped { who, .. }
            | GameRule::DrawLimit { who, .. }
            | GameRule::UntapLimit { who, .. }
            | GameRule::MaxHandSize { who, .. }
            | GameRule::CantCastSpells { who, .. } => (self.whose(who), -3.0),
            GameRule::CantBeRegenerated(who) | GameRule::DamageStaysOn(who) => {
                (self.whose(who), -0.5)
            }
            GameRule::DamageStaysFrom(who) => (self.whose(who), 0.5),
            GameRule::IgnoreHexproof {
                what: Some(what), ..
            } => (self.whose(what), -2.0),
            GameRule::HandSizeChange { who, by } => (self.whose(who), size(by)),
            GameRule::CantLoseLife(who)
            | GameRule::NoLifeLossFromDamage(who)
            | GameRule::LifeFloor { who, .. }
            | GameRule::PlayersHave { who, .. }
            | GameRule::NoMaxHandSize(who)
            | GameRule::AdditionalLandPlays { who, .. }
            | GameRule::CantLoseGame { who, .. }
            | GameRule::CantBeCountered(who)
            | GameRule::ToughnessAssignsDamage(who)
            | GameRule::KeepUnspentMana { who, .. }
            | GameRule::NextSpell { who, .. } => (self.whose(who), 3.0),
            GameRule::MayCast(permission) => (self.whose(&permission.who), 2.5),
            GameRule::DamageCantBePrevented { source, .. } => (self.held(source), 0.5),
            GameRule::AttackTax { attackers, .. }
            | GameRule::R6601AttackTaxPerCounter { attackers, .. } => (self.held(attackers), -4.0),
            GameRule::BlockTax {
                blockers,
                attackers,
                ..
            } => {
                if self.held(attackers) == Whose::Theirs {
                    (Whose::Theirs, 3.0)
                } else {
                    (self.held(blockers), -3.0)
                }
            }
            GameRule::Combat { who, quirk } => (self.whose(who), quirk_worth(quirk)),
            GameRule::UntapDuring { what, .. } => (self.held(what), 4.0),
            GameRule::ManaProduced { what, .. } => (self.held(what), 0.0),
            GameRule::Cant { who, action } => (
                self.forbidden(self.whose(who), action),
                prohibited_worth(action),
            ),
            _ => return,
        };
        self.count(whose, worth);
    }

    /// Whom `action` being impossible for `whose` touches: the source of a forbidden activation counts too.
    fn forbidden(&self, whose: Whose, action: &Prohibited) -> Whose {
        let touched = |selector: &Selector| match self.held(selector) {
            Whose::Theirs => Whose::Theirs,
            _ => whose,
        };
        match action {
            Prohibited::ActivateKind { sources, .. } | Prohibited::Activate(sources) => {
                touched(sources)
            }
            _ => whose,
        }
    }

    /// Counts what replacing `when` by `by` does to the target's side.
    pub(super) fn replacement(&mut self, when: &'a ReplaceWhen, by: &'a ReplaceBy) {
        let more = matches!(
            by,
            ReplaceBy::Multiply(_)
                | ReplaceBy::Add(_)
                | ReplaceBy::AddAmount(_)
                | ReplaceBy::MayAddAmount(_)
                | ReplaceBy::LossTimes(_)
        );
        let (whose, worth) = match when {
            ReplaceWhen::Damage { to, source, .. } => {
                let to = to.as_ref().map_or(Whose::Other, |to| self.whose(to));
                let source = self.held(source);
                if to == Whose::Theirs {
                    (to, if more { -4.0 } else { 4.0 })
                } else if source == Whose::Theirs {
                    (source, if more { 4.0 } else { -7.0 })
                } else {
                    (Whose::Other, 0.0)
                }
            }
            ReplaceWhen::Destroyed { what } => (self.held(what), 4.0),
            ReplaceWhen::LifeGain { who, .. } | ReplaceWhen::Draw { who, .. } => {
                (self.whose(who), if more { 4.0 } else { -4.0 })
            }
            ReplaceWhen::LifeLoss { who } => (self.whose(who), if more { -4.0 } else { 4.0 }),
            ReplaceWhen::LoseGame { who } => (self.whose(who), 6.0),
            ReplaceWhen::R115UntapStep { what } => (self.held(what), -5.0),
            ReplaceWhen::ZoneChange { what, .. } => (
                self.held(what),
                match by {
                    ReplaceBy::MoveTo(_) => -0.5,
                    _ => 0.0,
                },
            ),
            _ => (Whose::Other, 0.0),
        };
        let before = self.bad;
        if let ReplaceBy::Instead(effects)
        | ReplaceBy::Plus(effects)
        | ReplaceBy::PreventAnd(effects)
        | ReplaceBy::PreventNextAnd(effects) = by
        {
            self.within(|place| place.share *= 0.5, |r| r.effects(effects));
        }
        // Damage that hits its player instead is no shield.
        if worth > 0.0 && self.bad > before {
            return;
        }
        let share = if matches!(by, ReplaceBy::R121PreventCountedNext(_)) {
            0.3
        } else {
            1.0
        };
        self.count(whose, share * worth);
    }
}

/// A fixed amount, `None` for one the game decides.
fn fixed(amount: &mtg_cards::value::Amount) -> Option<f64> {
    match amount {
        mtg_cards::value::Amount::Fixed(n) => Some(f64::from(*n)),
        _ => None,
    }
}

/// What a combat quirk is worth to the creature that has it.
const fn quirk_worth(quirk: &CombatQuirk) -> f64 {
    match quirk {
        CombatQuirk::CantAttackAlone
        | CombatQuirk::CantBlockAlone
        | CombatQuirk::AttackWithOthers { .. }
        | CombatQuirk::BlockWithOthers { .. }
        | CombatQuirk::AttackIfAnyAttacks(_)
        | CombatQuirk::R109DefenderAssigns => -3.0,
        CombatQuirk::AttackAlone => -1.5,
        CombatQuirk::AssignsNoCombatDamage => -7.0,
        _ => 3.0,
    }
}

/// What it is worth to an object or player that `action` can't happen to or by them.
const fn prohibited_worth(action: &Prohibited) -> f64 {
    match action {
        Prohibited::BeTargeted(_)
        | Prohibited::BeCountered(_)
        | Prohibited::BeTargetedByWallsOnly
        | Prohibited::Sacrifice
        | Prohibited::BeAttachedBy(_)
        | Prohibited::BecomeSuspected => 2.0,
        Prohibited::Untap => -6.0,
        Prohibited::SkipTurn => -10.0,
        Prohibited::Transform | Prohibited::PutCounter | Prohibited::Crew => -2.0,
        _ => -4.0,
    }
}
