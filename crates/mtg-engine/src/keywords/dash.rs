//! Dash (CR 702.109): "You may cast this card for its dash cost. If you do, it gains haste, and it's returned from the
//! battlefield to its owner's hand at the beginning of the next end step."
//!
//! The cost is an alternative cost chosen with the cast (`ways.rs`). The keyword adds a static ability that gives the
//! permanent haste while it was cast that way; the resolving spell sets up the return (`cle_resolution_riders.rs`).

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::Modification;
use mtg_cards::refs::{Ref, ZoneKind};
use mtg_cards::value::{CastWay, Condition};

use super::KeywordRules;

/// The rules of dash.
#[derive(Debug)]
pub(super) struct Dash;

impl KeywordRules for Dash {
    fn adds_abilities(&self, keyword: &Keyword) -> Vec<Ability> {
        if !matches!(keyword, Keyword::Dash(_)) {
            return Vec::new();
        }
        vec![haste_when_cast(CastWay::Dash)]
    }
}

/// "If its dash (or blitz) cost was paid, it has haste."
pub(super) fn haste_when_cast(way: CastWay) -> Ability {
    Ability::Static {
        affected: Ref::This,
        mods: vec![Modification::AddKeyword(Keyword::Haste)],
        condition: Some(Condition::CastWith(way)),
        defining: false,
        from: ZoneKind::Battlefield,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: Dash adds a static ability of haste for a permanent cast for its dash cost and nothing else, and no other keyword adds it.
    use mtg_cards::cost::Cost;
    use rstest::rstest;

    use super::*;

    fn cost_of(mana: &str) -> Cost {
        Cost::mana(mana.parse().unwrap())
    }

    #[rstest]
    #[case::one_red("{R}")]
    #[case::generic_and_colored("{2}{R}")]
    #[case::two_colors("{3}{B}{R}")]
    fn dash_adds_haste_for_a_dashed_permanent(#[case] mana: &str) {
        let added = Dash.adds_abilities(&Keyword::Dash(cost_of(mana)));
        let [
            Ability::Static {
                mods, condition, ..
            },
        ] = added.as_slice()
        else {
            panic!("one static, got {added:?}");
        };
        assert_eq!(mods, &[Modification::AddKeyword(Keyword::Haste)]);
        assert_eq!(*condition, Some(Condition::CastWith(CastWay::Dash)));
    }

    #[rstest]
    #[case::flashback(Keyword::Flashback(cost_of("{1}")))]
    #[case::evoke(Keyword::Evoke(cost_of("{1}")))]
    #[case::haste(Keyword::Haste)]
    fn no_other_keyword_adds_it(#[case] keyword: Keyword) {
        assert_eq!(Dash.adds_abilities(&keyword), []);
    }
}
