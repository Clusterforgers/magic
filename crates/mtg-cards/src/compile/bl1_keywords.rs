//! Keyword lines with a quality before the keyword or in its cost (bl1): "Snow swampwalk", "Legendary landwalk",
//! "Nonbasic landwalk" (CR 702.14), "Wizardcycling {2}", "Artifact landcycling {2}" (CR 702.29), "Cumulative upkeep {G}
//! or {W}" as one hybrid symbol a counter (CR 702.24a), "Equip Shaman, Warlock, or Wizard {1}" (CR 702.6), "Affinity
//! for outlaws" (CR 205.3m), "Enchant red or green creature" and the costs in words only a keyword prints ("Pay life
//! equal to this creature's power", "Waterbend {4}").

use std::str::FromStr;

use mtg_core::card::{CardType, Subtype, Supertype};
use mtg_core::color::Color;

use crate::cost::{Cost, CostItem};
use crate::keyword::Keyword;
use crate::mana::ManaCostX;
use crate::refs::{Pred, Ref, Selector};
use crate::value::{Amount, StatKind};

/// The land types a walk or a cycling names after a quality.
const BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// The two words of an item whose second word ends in `suffix` after a quality ("Snow swampwalk"), lowercased, with
/// the rest of the item.
fn qualified<'a>(item: &'a str, suffix: &str) -> Option<(String, String, &'a str)> {
    let (quality, after) = item.split_once(' ')?;
    let word_len = after.find([' ', '\u{2014}']).unwrap_or(after.len());
    let word = &after[..word_len];
    let kind = word.strip_suffix(suffix)?;
    let alphabetic = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_alphabetic());
    (alphabetic(quality) && alphabetic(kind)).then_some(())?;
    Some((
        quality.to_ascii_lowercase(),
        kind.to_ascii_lowercase(),
        after[word_len..].trim_start(),
    ))
}

/// The quality of a walk: "snow", "legendary", or "nonbasic" (CR 205.4).
fn walk_quality(quality: &str) -> Option<Pred> {
    match quality {
        "snow" => Some(Pred::Supertype(Supertype::Snow)),
        "legendary" => Some(Pred::Supertype(Supertype::Legendary)),
        "nonbasic" => Some(Pred::Not(Box::new(Pred::Supertype(Supertype::Basic)))),
        _ => None,
    }
}

/// "land" or a basic land type, lowercase, as the predicate it names.
fn land_kind(kind: &str) -> Option<Pred> {
    if kind == "land" {
        return Some(Pred::Type(CardType::Land));
    }
    BASIC_LAND_TYPES
        .iter()
        .find(|land| land.eq_ignore_ascii_case(kind))
        .map(|land| Pred::Subtype(Subtype((*land).to_owned())))
}

/// Whether an item is a walk with a quality first ("Snow swampwalk"): `find` names it a landwalk.
pub(super) fn bl1_is_qualified_walk(item: &str) -> bool {
    bl1_qualified_walk(item).is_some()
}

/// "Snow swampwalk", "Legendary landwalk", "Nonbasic landwalk": the land the defending player controls has the quality
/// and the type (CR 702.14c).
pub(super) fn bl1_qualified_walk(item: &str) -> Option<Keyword> {
    let (quality, kind, rest) = qualified(item, "walk")?;
    rest.is_empty().then_some(())?;
    Some(Keyword::Landwalk(Selector(vec![
        land_kind(&kind)?,
        walk_quality(&quality)?,
    ])))
}

/// Whether an item is a cycling with a type first ("Artifact landcycling {2}"): `find` names it a typecycling.
pub(super) fn bl1_is_qualified_cycling(item: &str) -> bool {
    qualified(item, "cycling").is_some_and(|(quality, kind, _)| cycling_quality(&quality, &kind).is_some())
}

/// "Artifact landcycling": an artifact land card.
fn cycling_quality(quality: &str, kind: &str) -> Option<Vec<Pred>> {
    (quality == "artifact" && kind == "land")
        .then(|| vec![Pred::Type(CardType::Land), Pred::Type(CardType::Artifact)])
}

/// The cards a typecycling searches for: "Artifact land" before `cycling`, or a subtype that is no land type
/// ("Wizardcycling", "Slivercycling"), which names a card of that subtype (CR 702.29e).
pub(super) fn bl1_cycling_find(item: &str) -> Option<Selector> {
    if let Some((quality, kind, _)) = qualified(item, "cycling") {
        return cycling_quality(&quality, &kind).map(Selector);
    }
    let word = item.split([' ', '\u{2014}']).next()?;
    let kind = word.strip_suffix("cycling")?;
    (kind.chars().next().is_some_and(char::is_uppercase)
        && super::read::subtypes::is_subtype(kind))
    .then(|| Selector(vec![Pred::Subtype(Subtype(kind.to_owned()))]))
}

/// "{G} or {W}": one hybrid symbol of the two colors (Arctic Nishoba pays either for each age counter).
pub(super) fn bl1_either_mana(rest: &str) -> Option<Cost> {
    let (first, second) = rest.split_once(" or ")?;
    let symbol = |text: &str| -> Option<char> {
        let inner = text.strip_prefix('{')?.strip_suffix('}')?;
        let mut chars = inner.chars();
        let color = chars.next().filter(|c| "WUBRG".contains(*c))?;
        chars.next().is_none().then_some(color)
    };
    let (first, second) = (symbol(first)?, symbol(second)?);
    (first != second).then_some(())?;
    [format!("{{{first}/{second}}}"), format!("{{{second}/{first}}}")]
        .iter()
        .find_map(|text| ManaCostX::from_str(text).ok())
        .map(Cost::mana)
}

/// "Shaman, Warlock, or Wizard" or "Shaman or Wizard": the creature types an equip names, as one "or" of subtypes.
pub(super) fn bl1_equip_kinds(words: &str) -> Option<Pred> {
    let spelled = words.replace(", or ", ", ").replace(" or ", ", ");
    let kinds: Vec<&str> = spelled.split(", ").collect();
    (kinds.len() > 1).then_some(())?;
    let preds = kinds
        .iter()
        .map(|kind| {
            super::read::subtypes::is_subtype(kind).then(|| Pred::Subtype(Subtype((*kind).to_owned())))
        })
        .collect::<Option<Vec<Pred>>>()?;
    Some(Pred::AnyOf(preds))
}

/// "red or green creature": a creature of either color, which `enchant_filter` reads as one color of a creature or
/// the other kind (Controlled Instincts, Encase in Ice).
pub(super) fn bl1_enchant_colors(rest: &str) -> Option<Selector> {
    let colors = rest.strip_suffix(" creature")?;
    let (first, second) = colors.split_once(" or ")?;
    let color = |word: &str| {
        COLOR_WORDS
            .iter()
            .find(|(name, _)| *name == word)
            .map(|(_, color)| *color)
    };
    let (first, second) = (color(first)?, color(second)?);
    (first != second).then_some(())?;
    Some(Selector(vec![
        Pred::Type(CardType::Creature),
        Pred::AnyOf(vec![Pred::Color(first), Pred::Color(second)]),
    ]))
}

/// The colors as an enchant line spells them.
const COLOR_WORDS: [(&str, Color); 5] = [
    ("white", Color::White),
    ("blue", Color::Blue),
    ("black", Color::Black),
    ("red", Color::Red),
    ("green", Color::Green),
];

/// "Affinity for outlaws": the Assassins, Mercenaries, Pirates, Rogues and Warlocks (CR 205.3m).
pub(super) fn bl1_outlaws(rest: &str) -> Option<Selector> {
    rest.eq_ignore_ascii_case("outlaws").then(|| {
        Selector(vec![Pred::AnyOf(
            ["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"]
                .into_iter()
                .map(|name| Pred::Subtype(Subtype(name.to_owned())))
                .collect(),
        )])
    })
}

/// A keyword cost in words that no ability cost prints: "Pay life equal to this creature's power" (or "~'s power")
/// and a fixed "Waterbend {4}" (CR 701.67).
pub(super) fn bl1_cost_words(words: &str) -> Option<Cost> {
    let power = || {
        Amount::Stat {
            of: Ref::This,
            stat: StatKind::Power,
        }
    };
    if let Some(whose) = words
        .strip_prefix("Pay life equal to ")
        .and_then(|rest| rest.strip_suffix(" power"))
    {
        return matches!(whose, "this creature's" | "~'s")
            .then(|| Cost(vec![CostItem::PayLife(power())]));
    }
    let number = words
        .strip_prefix("Waterbend {")?
        .strip_suffix('}')?
        .parse::<i32>()
        .ok()
        .filter(|number| *number > 0)?;
    Some(Cost(vec![CostItem::Waterbend(Amount::Fixed(number))]))
}

#[cfg(test)]
mod tests {
    //! Goal: a walk or a cycling with a quality first, an "or" of two mana symbols in a cumulative upkeep, an equip for
    //! several creature types, affinity for outlaws and a ward paid in life equal to power or by waterbending read as
    //! the keywords cards print; other qualities, kinds, symbols and words stay unread.
    use rstest::rstest;

    use super::super::keywords::read;
    use super::*;

    fn walks(preds: Vec<Pred>) -> Option<Keyword> {
        Some(Keyword::Landwalk(Selector(preds)))
    }

    fn snow() -> Pred {
        Pred::Supertype(Supertype::Snow)
    }

    fn subtype(name: &str) -> Pred {
        Pred::Subtype(Subtype(name.to_owned()))
    }

    fn mana(text: &str) -> Cost {
        Cost::mana(text.parse().unwrap())
    }

    fn finds(preds: Vec<Pred>, cost: &str) -> Option<Keyword> {
        Some(Keyword::Typecycling {
            find: Selector(preds),
            cost: mana(cost),
        })
    }

    #[rstest]
    #[case::snow_swampwalk("Snow swampwalk", walks(vec![subtype("Swamp"), snow()]))]
    #[case::snow_forestwalk("Snow forestwalk", walks(vec![subtype("Forest"), snow()]))]
    #[case::snow_landwalk("Snow landwalk", walks(vec![Pred::Type(CardType::Land), snow()]))]
    #[case::legendary_landwalk(
        "Legendary landwalk",
        walks(vec![Pred::Type(CardType::Land), Pred::Supertype(Supertype::Legendary)])
    )]
    #[case::lowercase_after_another_keyword(
        "legendary landwalk",
        walks(vec![Pred::Type(CardType::Land), Pred::Supertype(Supertype::Legendary)])
    )]
    #[case::nonbasic_landwalk(
        "Nonbasic landwalk",
        walks(vec![Pred::Type(CardType::Land), Pred::Not(Box::new(Pred::Supertype(Supertype::Basic)))])
    )]
    #[case::plain_walk_still_reads("Swampwalk", walks(vec![subtype("Swamp")]))]
    #[case::wizardcycling("Wizardcycling {2}", finds(vec![subtype("Wizard")], "{2}"))]
    #[case::slivercycling("Slivercycling {3}", finds(vec![subtype("Sliver")], "{3}"))]
    #[case::halflingcycling("Halflingcycling {4}", finds(vec![subtype("Halfling")], "{4}"))]
    #[case::artifact_landcycling(
        "Artifact landcycling {2}",
        finds(vec![Pred::Type(CardType::Land), Pred::Type(CardType::Artifact)], "{2}")
    )]
    #[case::plains_cycling_still_reads("Plainscycling {2}", finds(vec![subtype("Plains")], "{2}"))]
    #[case::cumulative_upkeep_either(
        "Cumulative upkeep {G} or {W}",
        Some(Keyword::CumulativeUpkeep(mana("{G/W}")))
    )]
    #[case::cumulative_upkeep_either_red(
        "Cumulative upkeep {R} or {G}",
        Some(Keyword::CumulativeUpkeep(mana("{R/G}")))
    )]
    #[case::equip_three_types(
        "Equip Shaman, Warlock, or Wizard {1}",
        Some(Keyword::EquipTo {
            to: Box::new(Selector(vec![Pred::AnyOf(vec![subtype("Shaman"), subtype("Warlock"), subtype("Wizard")])])),
            cost: mana("{1}"),
        })
    )]
    #[case::equip_by_sacrifice(
        "Equip\u{2014}Sacrifice a creature.",
        Some(Keyword::Equip(Cost(vec![CostItem::Sacrifice {
            count: Amount::one(),
            filter: Selector(vec![Pred::Type(CardType::Creature)]),
        }])))
    )]
    #[case::equip_by_energy(
        "Equip\u{2014}Pay {E}{E}.",
        Some(Keyword::Equip(Cost(vec![CostItem::PayEnergy(Amount::Fixed(2))])))
    )]
    #[case::cycling_by_sacrifice(
        "Cycling\u{2014}Sacrifice a land.",
        Some(Keyword::Cycling(Cost(vec![CostItem::Sacrifice {
            count: Amount::one(),
            filter: Selector(vec![Pred::Type(CardType::Land)]),
        }])))
    )]
    #[case::affinity_for_outlaws(
        "Affinity for outlaws",
        Some(Keyword::Affinity(Selector(vec![Pred::AnyOf(
            ["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"].map(subtype).to_vec()
        )])))
    )]
    #[case::ward_life_equal_to_power(
        "Ward\u{2014}Pay life equal to this creature's power.",
        Some(Keyword::Ward(Cost(vec![CostItem::PayLife(Amount::Stat { of: Ref::This, stat: StatKind::Power })])))
    )]
    #[case::ward_life_equal_to_the_named_power(
        "Ward\u{2014}Pay life equal to ~'s power.",
        Some(Keyword::Ward(Cost(vec![CostItem::PayLife(Amount::Stat { of: Ref::This, stat: StatKind::Power })])))
    )]
    #[case::ward_waterbend(
        "Ward\u{2014}Waterbend {4}.",
        Some(Keyword::Ward(Cost(vec![CostItem::Waterbend(Amount::Fixed(4))])))
    )]
    #[case::enchant_red_or_green(
        "Enchant red or green creature",
        Some(Keyword::Enchant(Selector(vec![
            Pred::Type(CardType::Creature),
            Pred::AnyOf(vec![Pred::Color(Color::Red), Pred::Color(Color::Green)]),
        ])))
    )]
    #[case::enchant_green_or_white(
        "Enchant green or white creature",
        Some(Keyword::Enchant(Selector(vec![
            Pred::Type(CardType::Creature),
            Pred::AnyOf(vec![Pred::Color(Color::Green), Pred::Color(Color::White)]),
        ])))
    )]
    fn a_keyword_with_a_quality_reads_as_printed(
        #[case] item: &str,
        #[case] expected: Option<Keyword>,
    ) {
        assert_eq!(read(item), expected);
    }

    #[rstest]
    #[case::artifact_walk("Artifact landwalk")]
    #[case::snow_desertwalk("Snow desertwalk")]
    #[case::two_qualities("Snow legendary landwalk")]
    #[case::basic_walk_quality("Basic swampwalk")]
    #[case::made_up_cycling("Bananacycling {2}")]
    #[case::lowercase_subtype_cycling("wizardcycling {2}")]
    #[case::snow_landcycling("Snow landcycling {2}")]
    #[case::either_same_color("Cumulative upkeep {G} or {G}")]
    #[case::either_generic("Cumulative upkeep {1} or {W}")]
    #[case::either_three("Cumulative upkeep {G} or {W} or {U}")]
    #[case::equip_one_made_up_kind("Equip Shaman or Banana {1}")]
    #[case::affinity_for_outlaw_cards("Affinity for outlaw cards")]
    #[case::ward_life_equal_to_toughness("Ward\u{2014}Pay life equal to this creature's toughness.")]
    #[case::ward_waterbend_nothing("Ward\u{2014}Waterbend {0}.")]
    // A land's mayhem plays it from the graveyard, which no way of the engine does yet.
    #[case::mayhem_of_a_land("Mayhem")]
    #[case::enchant_one_color_twice("Enchant red or red creature")]
    #[case::enchant_a_made_up_color("Enchant red or plaid creature")]
    fn a_near_miss_stays_unread(#[case] item: &str) {
        assert_eq!(read(item), None, "{item}");
    }
}
