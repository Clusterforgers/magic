//! Blitz (CR 702.152): "You may cast this card by paying [cost] rather than its mana cost. If you do, it gains haste and
//! 'When this permanent is put into a graveyard from the battlefield, draw a card.' Sacrifice it at the beginning of the
//! next end step."
//!
//! The cost is an alternative cost chosen with the cast (`ways.rs`). Like dash (`dash.rs`) the
//! keyword adds haste, and an ability that draws a card when the permanent dies. Both work only while the permanent was
//! cast that way, so a copy has neither; the resolving spell sets up the sacrifice (`cle_resolution_riders.rs`).

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Ref, Selector, ZoneKind};
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::{Amount, CastWay, Condition};

use super::KeywordRules;
use super::dash::haste_when_cast;

/// The rules of blitz.
#[derive(Debug)]
pub(super) struct Blitz;

impl KeywordRules for Blitz {
    fn adds_abilities(&self, keyword: &Keyword) -> Vec<Ability> {
        if !matches!(keyword, Keyword::Blitz(_)) {
            return Vec::new();
        }
        vec![haste_when_cast(CastWay::Blitz), draw_when_it_dies()]
    }
}

/// "When this permanent is put into a graveyard from the battlefield, draw a card." The condition reads the permanent as
/// it was when it died.
fn draw_when_it_dies() -> Ability {
    Ability::Triggered {
        when: TriggerPattern::ZoneChange {
            what: Selector::this(),
            from: Some(ZoneKind::Battlefield),
            to: Some(ZoneKind::Graveyard),
        },
        intervening_if: Some(Condition::CastWith(CastWay::Blitz)),
        limit: None,
        from: ZoneKind::Battlefield,
        targets: Vec::new(),
        effects: vec![Effect::Draw {
            bind: None,
            who: Ref::You,
            count: Amount::one(),
        }],
    }
}

#[cfg(test)]
mod tests {
    //! Goal: Blitz adds haste and a trigger that draws a card when the permanent dies, each only for a permanent cast for its blitz cost, and no other keyword adds them.
    use mtg_cards::cost::Cost;
    use mtg_cards::modify::Modification;
    use rstest::rstest;

    use super::*;

    fn cost_of(mana: &str) -> Cost {
        Cost::mana(mana.parse().unwrap())
    }

    #[rstest]
    #[case::one_red("{R}")]
    #[case::generic_and_colored("{2}{R}")]
    #[case::two_colors("{3}{B}{R}")]
    fn blitz_adds_haste_and_a_draw_on_death(#[case] mana: &str) {
        let added = Blitz.adds_abilities(&Keyword::Blitz(cost_of(mana)));
        let [
            Ability::Static {
                mods, condition, ..
            },
            Ability::Triggered {
                when: TriggerPattern::ZoneChange { to: dies, .. },
                intervening_if: draws_if,
                effects: draws,
                ..
            },
        ] = added.as_slice()
        else {
            panic!("a static and a trigger, got {added:?}");
        };
        assert_eq!(mods, &[Modification::AddKeyword(Keyword::Haste)]);
        let blitzed = Some(Condition::CastWith(CastWay::Blitz));
        assert_eq!(*condition, blitzed);
        assert_eq!(*draws_if, blitzed);
        assert_eq!(*dies, Some(ZoneKind::Graveyard));
        assert!(matches!(draws.as_slice(), [Effect::Draw { .. }]));
    }

    #[rstest]
    #[case::dash(Keyword::Dash(cost_of("{1}")))]
    #[case::flashback(Keyword::Flashback(cost_of("{1}")))]
    #[case::haste(Keyword::Haste)]
    fn no_other_keyword_adds_them(#[case] keyword: Keyword) {
        assert_eq!(Blitz.adds_abilities(&keyword), []);
    }
}
