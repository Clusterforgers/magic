//! One keyword twice on a card with two costs: a card with flashback {1}{U}, pay 3 life, that also gains flashback {3}{U}
//! may be cast for either (CR 601.2b, 702.34a). Each different cost of a keyword is a way of its own; the ways share their
//! `CastWay` and are told apart by the instance kept in `Way::variant`.
//!
//! The bits of `Way::variant` this file uses lie between those of the required costs the caster chooses between
//! (`announce/required.rs`) and the mark of a creature tapped for harmonize (`c9_emerge_ways.rs`).

use mtg_cards::cost::Cost;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CastWay;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::keywords::keywords_of;
use crate::state::GameState;
use crate::ways::Way;

/// The first bit of the instance in `Way::variant`.
const SHIFT: u32 = 4;

/// The most instances told apart: three bits of `Way::variant`.
const MOST: usize = 8;

/// The way of casting a keyword gives and its cost, for each keyword with one cost paid in place of the mana cost.
fn way_and_cost(keyword: &Keyword) -> Option<(CastWay, &Cost)> {
    Some(match keyword {
        Keyword::Flashback(cost) => (CastWay::Flashback, cost),
        Keyword::Escape(cost) => (CastWay::Escape, cost),
        Keyword::R116BeamMeUp(cost) => (CastWay::R116BeamMeUp, cost),
        Keyword::Evoke(cost) => (CastWay::Evoke, cost),
        Keyword::Overload(cost) => (CastWay::Overload, cost),
        Keyword::Cleave { cost, .. } => (CastWay::Cleave, cost),
        Keyword::Dash(cost) => (CastWay::Dash, cost),
        Keyword::Bestow(cost) => (CastWay::Bestow, cost),
        Keyword::Blitz(cost) => (CastWay::Blitz, cost),
        Keyword::Mutate(cost) => (CastWay::Mutate, cost),
        Keyword::Prowl(cost) => (CastWay::Prowl, cost),
        Keyword::Mayhem(cost) => (CastWay::Mayhem, cost),
        Keyword::Spectacle(cost) => (CastWay::Spectacle, cost),
        Keyword::Freerunning(cost) => (CastWay::Freerunning, cost),
        Keyword::Awaken { cost, .. } => (CastWay::Awaken, cost),
        Keyword::Prototype { cost, .. } => (CastWay::Prototype, cost),
        Keyword::Foretell(cost) => (CastWay::Foretold, cost),
        Keyword::Madness(cost) => (CastWay::Madness, cost),
        Keyword::Miracle(cost) => (CastWay::Miracle, cost),
        Keyword::Suspend { cost, .. } => (CastWay::R122SuspendCost, cost),
        _ => return None,
    })
}

/// The cost `keyword` pays for the way `way`, when it is the keyword of that way.
pub(crate) fn cost_for(keyword: &Keyword, way: CastWay) -> Option<&Cost> {
    way_and_cost(keyword)
        .filter(|(own, _)| *own == way)
        .map(|(_, cost)| cost)
}

/// The different costs the card `id` has for each way of casting, in the order `player` is offered them: its own
/// keywords, the foretell cost it kept, then what static abilities give the spell.
pub(crate) fn costs(state: &GameState, player: PlayerId, id: ObjectId) -> Vec<(CastWay, Cost)> {
    let kept = crate::r110_foretell::r110_kept_keyword(state, id);
    let given = crate::spell_keywords::given_to_spell(state, player, id);
    costs_among(state, id, kept.as_ref(), &given)
}

/// [`costs`], where the keyword the card kept as it was foretold and those static abilities give the spell are known.
pub(crate) fn costs_among(
    state: &GameState,
    id: ObjectId,
    kept: Option<&Keyword>,
    given: &[Keyword],
) -> Vec<(CastWay, Cost)> {
    let mut found: Vec<(CastWay, Cost)> = Vec::new();
    let mut add = |keyword: &Keyword| {
        if let Some((way, cost)) = way_and_cost(keyword)
            && !found.iter().any(|(had, paid)| *had == way && paid == cost)
        {
            found.push((way, cost.clone()));
        }
    };
    keywords_of(state, id).into_iter().for_each(&mut add);
    kept.into_iter().for_each(&mut add);
    given.iter().for_each(&mut add);
    found
}

/// The cost the way `way` with the mark `variant` pays for the card `id`.
pub(crate) fn cost_of(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: CastWay,
    variant: u8,
) -> Option<Cost> {
    let instance = usize::from(variant >> SHIFT) % MOST;
    costs(state, player, id)
        .into_iter()
        .filter(|(own, _)| *own == way)
        .nth(instance)
        .map(|(_, cost)| cost)
}

/// Adds the way `keyword` gives to `ways`, marked with its instance among `costs`; a way for the same cost, and a second one
/// of a keyword without a cost of its own, is there already.
pub(crate) fn add(ways: &mut Vec<Way>, costs: &[(CastWay, Cost)], keyword: &Keyword, mut way: Way) {
    let instance = way_and_cost(keyword).and_then(|(own, cost)| {
        costs
            .iter()
            .filter(|(other, _)| *other == own)
            .position(|(_, paid)| paid == cost)
    });
    let mark = instance
        .filter(|instance| *instance < MOST)
        .and_then(|instance| u8::try_from(instance).ok())
        .unwrap_or(0);
    way.variant |= mark << SHIFT;
    if !ways
        .iter()
        .any(|had| had.alternative == way.alternative && had.variant == way.variant)
    {
        ways.push(way);
    }
}

/// Marks the ways `way` among `ways`, which bring their cost along, with their instance: a card with an emerge cost of its
/// own that a static ability gives another ("Each creature spell you cast has emerge") is cast for either.
pub(crate) fn tell_apart(ways: &mut [Way], way: CastWay) {
    let same = ways
        .iter_mut()
        .filter(|had| had.alternative == Some(way))
        .take(MOST);
    for (had, instance) in same.zip(0_u8..) {
        had.variant |= instance << SHIFT;
    }
}

#[cfg(test)]
mod tests {
    //! Goal: each different cost of a keyword is a way of its own whose mark names its cost again, and an equal cost is one way.
    use mtg_cards::ability::Ability;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::zones::Zone;

    fn mana(cost: &str) -> Cost {
        Cost::mana(cost.parse().unwrap())
    }

    fn with(keywords: Vec<Keyword>) -> (GameState, ObjectId) {
        let mut card = creature("Card", 1, 1).as_ref().clone();
        for keyword in keywords {
            card = card.with_rules(Ability::Keyword(keyword));
        }
        let game = state(
            vec![vec![std::sync::Arc::new(card)], Vec::new()],
            vec![Vec::new(), Vec::new()],
        );
        let id = game.zone(Zone::Hand(PlayerId(0)))[0];
        (game, id)
    }

    #[rstest]
    #[case::one(1, &[0])]
    #[case::two(2, &[0, 1])]
    #[case::more_than_are_told_apart(9, &[0, 1, 2, 3, 4, 5, 6, 7, 0])]
    fn ways_with_a_cost_of_their_own_are_told_apart(#[case] ways: usize, #[case] instances: &[u8]) {
        let plain = Way {
            alternative: Some(CastWay::Emerge),
            label: String::new(),
            mana: None,
            instant: true,
            variant: 0,
            parts: Vec::new(),
        };
        let other = Way {
            alternative: Some(CastWay::Evoke),
            ..plain.clone()
        };
        let mut offered = vec![plain; ways];
        offered.insert(1, other);
        tell_apart(&mut offered, CastWay::Emerge);
        assert_eq!(offered.remove(1).variant, 0);
        let found: Vec<u8> = offered.iter().map(|way| way.variant >> SHIFT).collect();
        assert_eq!(found, instances);
    }

    #[rstest]
    #[case::one(&["{R}"], &["{R}"])]
    #[case::two(&["{R}", "{1}{U}"], &["{R}", "{1}{U}"])]
    #[case::equal(&["{R}", "{R}"], &["{R}"])]
    #[case::equal_after_another(&["{R}", "{2}", "{R}"], &["{R}", "{2}"])]
    fn a_way_is_offered_for_each_different_cost(#[case] costs_had: &[&str], #[case] ways: &[&str]) {
        for keyword in [Keyword::Flashback, Keyword::Madness, Keyword::Miracle] {
            let (game, id) = with(costs_had.iter().map(|cost| keyword(mana(cost))).collect());
            let found = costs(&game, PlayerId(0), id);
            let expected: Vec<Cost> = ways.iter().map(|cost| mana(cost)).collect();
            let paid: Vec<Cost> = found.iter().map(|(_, cost)| cost.clone()).collect();
            assert_eq!(paid, expected);

            let way = found[0].0;
            let mut offered = Vec::new();
            for cost in &expected {
                let plain = Way {
                    alternative: Some(way),
                    label: String::new(),
                    mana: None,
                    instant: true,
                    variant: 0,
                    parts: Vec::new(),
                };
                add(&mut offered, &found, &keyword(cost.clone()), plain);
            }
            let named: Vec<Cost> = offered
                .iter()
                .filter_map(|each| cost_of(&game, PlayerId(0), id, way, each.variant))
                .collect();
            assert_eq!(named, expected);
        }
    }
}
