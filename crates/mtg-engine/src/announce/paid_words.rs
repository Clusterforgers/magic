//! The optional costs a spell was cast with, in words for the log: "kicked twice", "with buyback", "entwined".

use mtg_core::ids::ObjectId;

use super::What;
use mtg_cards::CardDefinition;
use mtg_cards::value::{CastWay, Condition};

use super::optional::{Optional, listed, read};
use super::price::ModeCosts;
use crate::choose::Choices;
use crate::choose::{label_of, modal_of};
use crate::keywords::{OptionalKind, gift};
use crate::price::Price;
use crate::resolve::spell_ability;
use crate::state::GameState;

/// The words of the alternative cost `choices` cast `spell` for ("with overload"), then of each optional cost paid, in
/// the order the card prints them, then of each mode chosen that has a cost of its own (Spree); a cost paid more than
/// once says how often. Empty for a plain cast.
pub(crate) fn paid_words(state: &GameState, spell: ObjectId, choices: &Choices) -> Vec<String> {
    let mut words = cost_list(state, spell, choices);
    words.extend(mode_words(state, spell, &choices.modes));
    words
}

/// The most letters of a mode's text the cast line quotes.
const MODE_LETTERS: usize = 80;

/// Each mode of `chosen` that adds a cost of its own, in the order chosen: `paying {1} for "Destroy target artifact"`.
fn mode_words(state: &GameState, spell: ObjectId, chosen: &[usize]) -> Vec<String> {
    if chosen.is_empty() {
        return Vec::new();
    }
    let Some((_, rules)) = spell_ability(state, spell) else {
        return Vec::new();
    };
    let (Some(costs), Some(modal)) = (ModeCosts::of(Some(&rules)), modal_of(&rules)) else {
        return Vec::new();
    };
    let name = state.object(spell).map(|object| object.card().name.clone());
    chosen
        .iter()
        .filter_map(|index| {
            let cost = costs.label(*index)?;
            let text = label_of(modal.modes.get(*index)?, name.as_deref());
            Some(mode_paid(cost, text.as_deref()))
        })
        .collect()
}

/// The words of one mode paid for: its cost and its text, cut to `MODE_LETTERS` and without its full stop.
fn mode_paid(cost: &str, text: Option<&str>) -> String {
    let Some(text) = text.map(|text| text.trim().trim_end_matches('.')) else {
        return format!("paying {cost} for a mode");
    };
    if text.chars().count() <= MODE_LETTERS {
        return format!("paying {cost} for \"{text}\"");
    }
    let cut: String = text.chars().take(MODE_LETTERS).collect();
    format!("paying {cost} for \"{}…\"", cut.trim_end())
}

/// The alternative cost and the optional costs paid (`paid_words`).
fn cost_list(state: &GameState, spell: ObjectId, choices: &Choices) -> Vec<String> {
    let way = choices
        .way
        .filter(|way| !unsaid(*way))
        .map(|way| format!("with {}", way_words(way).replace(' ', "-")));
    if choices.optional_costs.is_empty() {
        return way.into_iter().collect();
    }
    let costs = read(state, &What::Spell(spell));
    let mut indices = choices.optional_costs.clone();
    indices.sort_unstable();
    indices.dedup();
    let paid = indices.into_iter().filter_map(|index| {
        let times = choices
            .optional_costs
            .iter()
            .filter(|paid| **paid == index)
            .count();
        let words = if index >= gift::SEAT_BASE {
            "promising a gift".to_owned()
        } else {
            cost_words(costs.get(index)?)?
        };
        Some(format!("{words}{}", times_words(times)))
    });
    way.into_iter().chain(paid).collect()
}

/// The words of one optional cost paid; none for a cost the log tells otherwise (mana paid for counters).
fn cost_words(cost: &Optional) -> Option<String> {
    const NAMED: [(&str, &str); 11] = [
        ("Multikicker", "kicked"),
        ("Kicker", "kicked"),
        ("Sticker kicker", "kicked with a sticker"),
        ("Buyback", "with buyback"),
        ("Entwine", "entwined"),
        ("Bargain", "bargained"),
        ("Conspire", "conspired"),
        ("Replicate", "replicated"),
        ("Squad", "with squad"),
        ("Casualty", "with casualty"),
        ("Offspring", "with offspring"),
    ];
    if cost.kind == OptionalKind::R6012fPayAnyAmount {
        return None;
    }
    let named = NAMED
        .iter()
        .find(|(name, _)| cost.label == *name || cost.label.starts_with(&format!("{name} ")));
    Some(match named {
        Some((_, words)) => (*words).to_owned(),
        None if cost.kind == OptionalKind::Kicker => "kicked".to_owned(),
        None => format!("paying {}", cost.label.to_lowercase()),
    })
}

/// " twice" or " 3 times" for a cost paid more than once.
fn times_words(times: usize) -> String {
    match times {
        0 | 1 => String::new(),
        2 => " twice".to_owned(),
        more => format!(" {more} times"),
    }
}

/// How a step judged a condition on the way `name` was cast, as a sentence ("Desolation Giant was kicked", "Torch
/// the Tower was not bargained"); none for a condition about anything else.
pub(crate) fn branch_words(
    name: &str,
    card: &CardDefinition,
    condition: &Condition,
    held: bool,
) -> Option<String> {
    if let Condition::Not(inner) = condition {
        return branch_words(name, card, inner, !held);
    }
    let not = if held { "" } else { "not " };
    let done = match condition {
        Condition::Kicked => "kicked".to_owned(),
        Condition::KickedWith(cost) => {
            let mana = Price::announced(cost).ok().and_then(|price| price.mana);
            mana.map_or_else(
                || "kicked".to_owned(),
                |mana| format!("kicked with its {mana} kicker"),
            )
        }
        Condition::AdditionalCostPaid => {
            let additional = listed(card)
                .into_iter()
                .find(|cost| matches!(cost.kind, OptionalKind::Additional | OptionalKind::Gift));
            match additional {
                Some(cost) if cost.kind == OptionalKind::Gift => {
                    let promised = if held { "a gift was" } else { "no gift was" };
                    return Some(format!("{promised} promised with {name}"));
                }
                Some(cost) => match cost_words(&cost) {
                    Some(words) if !words.starts_with("paying ") && !words.starts_with("with ") => {
                        words
                    }
                    _ => {
                        let paid = if held { "was" } else { "was not" };
                        return Some(format!("the additional cost of {name} {paid} paid"));
                    }
                },
                None => "cast with its additional cost".to_owned(),
            }
        }
        Condition::CastWith(way) => format!("cast for its {} cost", way_words(*way)),
        _ => return None,
    };
    Some(format!("{name} was {not}{done}"))
}

/// Whether the cast line leaves the way unsaid: no keyword stands for it, or another line tells it.
fn unsaid(way: CastWay) -> bool {
    matches!(
        way,
        CastWay::Free
            | CastWay::Alternative
            | CastWay::FaceDown
            | CastWay::R6008FaceDown
            | CastWay::Suspend
            | CastWay::R122SuspendCost
            | CastWay::Mutate
            | CastWay::Offering
            | CastWay::R116BeamMeUp
    )
}

/// An alternative cost in lower-case words: `JumpStart` is "jump start".
fn way_words(way: CastWay) -> String {
    let debug = format!("{way:?}");
    let mut words = String::new();
    for (at, letter) in debug.char_indices() {
        if letter.is_uppercase() && at > 0 {
            words.push(' ');
        }
        words.extend(letter.to_lowercase());
    }
    words
}
#[cfg(test)]
mod tests {
    //! Goal: each optional cost paid reads as the log says it (kicked, with buyback, entwined, bargained, a promised
    //! gift, an additional cost by its words), once per cost after the alternative cost ("with overload"), with how often a repeated cost was paid, and a
    //! condition on how the spell was cast reads as what it judged ("Desolation Giant was kicked", "was not bargained").
    use rstest::rstest;

    use super::*;

    fn cost(label: &str, kind: OptionalKind) -> Optional {
        Optional {
            kind,
            ..Optional::mana_only(label, "{1}", false)
        }
    }

    #[rstest]
    #[case::kicker("Kicker {W}{W}", OptionalKind::Kicker, Some("kicked"))]
    #[case::multikicker("Multikicker {1}{G}", OptionalKind::Kicker, Some("kicked"))]
    #[case::buyback("Buyback {3}", OptionalKind::Buyback, Some("with buyback"))]
    #[case::entwine("Entwine {2}", OptionalKind::Entwine, Some("entwined"))]
    #[case::bargain("Bargain", OptionalKind::Additional, Some("bargained"))]
    #[case::replicate("Replicate {U}", OptionalKind::Repeated, Some("replicated"))]
    #[case::additional(
        "Sacrifice a creature",
        OptionalKind::Additional,
        Some("paying sacrifice a creature")
    )]
    #[case::any_amount("{1}", OptionalKind::R6012fPayAnyAmount, None)]
    fn a_paid_cost_reads_by_its_keyword(
        #[case] label: &str,
        #[case] kind: OptionalKind,
        #[case] words: Option<&str>,
    ) {
        assert_eq!(cost_words(&cost(label, kind)).as_deref(), words);
    }

    #[rstest]
    #[case::whole(
        "{1}",
        Some("Destroy target artifact."),
        r#"paying {1} for "Destroy target artifact""#
    )]
    #[case::no_text("{2}{R}", None, "paying {2}{R} for a mode")]
    #[case::long(
        "{1}",
        Some("Put a +1/+1 counter on each creature target player controls, then that player draws a card for each creature they control."),
        r#"paying {1} for "Put a +1/+1 counter on each creature target player controls, then that player dr…""#
    )]
    fn a_mode_paid_for_reads_as_its_cost_and_its_text(
        #[case] cost: &str,
        #[case] text: Option<&str>,
        #[case] words: &str,
    ) {
        assert_eq!(mode_paid(cost, text), words);
    }

    #[rstest]
    #[case(1, "")]
    #[case(2, " twice")]
    #[case(5, " 5 times")]
    fn a_repeated_cost_says_how_often(#[case] times: usize, #[case] words: &str) {
        assert_eq!(times_words(times), words);
    }

    fn card(keywords: Vec<mtg_cards::keyword::Keyword>) -> std::sync::Arc<CardDefinition> {
        let mut card = CardDefinition::new("Desolation Giant")
            .with_type(mtg_core::card::CardType::Creature)
            .with_power_toughness(3, 3)
            .with_mana_cost(mtg_core::mana::ManaCost::parse("{2}{R}{R}").unwrap());
        for keyword in keywords {
            card = card.with_rules(mtg_cards::ability::Ability::Keyword(keyword));
        }
        std::sync::Arc::new(card)
    }

    fn kicker(cost: &str) -> mtg_cards::cost::Cost {
        mtg_cards::cost::Cost::mana(cost.parse().unwrap())
    }

    #[rstest]
    #[case::none(vec![mtg_cards::keyword::Keyword::Kicker(kicker("{W}{W}"))], vec![], vec![])]
    #[case::kicked(vec![mtg_cards::keyword::Keyword::Kicker(kicker("{W}{W}"))], vec![0], vec!["kicked"])]
    #[case::multikicked(vec![mtg_cards::keyword::Keyword::Multikicker(kicker("{1}"))], vec![0, 0, 0], vec!["kicked 3 times"])]
    #[case::bargained(vec![mtg_cards::keyword::Keyword::Bargain], vec![0], vec!["bargained"])]
    #[case::kicked_and_bought_back(
        vec![mtg_cards::keyword::Keyword::Kicker(kicker("{1}")), mtg_cards::keyword::Keyword::Buyback(kicker("{3}"))],
        vec![0, 1],
        vec!["kicked", "with buyback"]
    )]
    fn a_cast_says_each_cost_it_paid(
        #[case] keywords: Vec<mtg_cards::keyword::Keyword>,
        #[case] paid: Vec<usize>,
        #[case] words: Vec<&str>,
    ) {
        let game = crate::fixtures::state(vec![vec![card(keywords)], vec![]], vec![vec![], vec![]]);
        let spell = game.zone(crate::zones::Zone::Hand(mtg_core::ids::PlayerId(0)))[0];
        let choices = Choices {
            optional_costs: paid,
            ..Choices::default()
        };
        assert_eq!(paid_words(&game, spell, &choices), words);
    }

    #[rstest]
    #[case::overload(Some(CastWay::Overload), vec![0], vec!["with overload", "kicked"])]
    #[case::jump_start(Some(CastWay::JumpStart), vec![], vec!["with jump-start"])]
    #[case::for_free(Some(CastWay::Free), vec![], vec![])]
    #[case::face_down(Some(CastWay::FaceDown), vec![0], vec!["kicked"])]
    fn a_cast_says_its_alternative_cost_first(
        #[case] way: Option<CastWay>,
        #[case] paid: Vec<usize>,
        #[case] words: Vec<&str>,
    ) {
        let kicker = mtg_cards::keyword::Keyword::Kicker(kicker("{1}"));
        let game =
            crate::fixtures::state(vec![vec![card(vec![kicker])], vec![]], vec![vec![], vec![]]);
        let spell = game.zone(crate::zones::Zone::Hand(mtg_core::ids::PlayerId(0)))[0];
        let choices = Choices {
            optional_costs: paid,
            way,
            ..Choices::default()
        };
        assert_eq!(paid_words(&game, spell, &choices), words);
    }

    #[rstest]
    #[case::kicked(Condition::Kicked, true, Some("Desolation Giant was kicked"))]
    #[case::not_kicked(Condition::Kicked, false, Some("Desolation Giant was not kicked"))]
    #[case::unless_kicked(
        Condition::Not(Box::new(Condition::Kicked)),
        false,
        Some("Desolation Giant was kicked")
    )]
    #[case::kicked_with(
        Condition::KickedWith(kicker("{W}{W}")),
        true,
        Some("Desolation Giant was kicked with its {W}{W} kicker")
    )]
    #[case::bargained(
        Condition::AdditionalCostPaid,
        false,
        Some("Desolation Giant was not bargained")
    )]
    #[case::overloaded(
        Condition::CastWith(CastWay::Overload),
        true,
        Some("Desolation Giant was cast for its overload cost")
    )]
    #[case::jump_start(
        Condition::CastWith(CastWay::JumpStart),
        true,
        Some("Desolation Giant was cast for its jump start cost")
    )]
    #[case::anything_else(Condition::YourTurn, true, None)]
    fn a_branch_on_the_cast_says_what_it_judged(
        #[case] condition: Condition,
        #[case] held: bool,
        #[case] words: Option<&str>,
    ) {
        let card = card(vec![
            mtg_cards::keyword::Keyword::Kicker(kicker("{W}{W}")),
            mtg_cards::keyword::Keyword::Bargain,
        ]);
        assert_eq!(
            branch_words("Desolation Giant", &card, &condition, held).as_deref(),
            words
        );
    }
}
