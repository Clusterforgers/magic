//! ef1: a static ability that sets the colors of what it affects (CR 105.3, layer 5), said with its other changes as the
//! card says them (checker only): "All Slivers are colorless.", "Each nonland permanent you control is all colors.",
//! "Enchanted creature gets +3/-1 and is black.", "As long as there are seven or more cards in your graveyard, this
//! creature gets +1/+1, is black, and has "...".", and a land that becomes a creature of a color: "Enchanted land is a
//! 3/3 black Ooze creature. It's still a land.", "Forests you control are 1/1 green Elf creatures that are still lands.".
//! The changes of one static ability apply each in its own layer, so the order of the data is not the order of the
//! words: the size comes first, then the color, the types, the keywords and the abilities in quotes.

use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use serde_json::json;

use super::super::super::selectors::{Form, color_name, granted_text, phrase_text};
use super::super::super::statics::given_text;
use super::super::super::subtypes::plural_subtype;
use super::super::super::written_memo::in_parts;
use crate::ability::Ability;
use crate::modify::Modification;
use crate::refs::Ref;
use crate::value::Amount;

/// The bonus the stand-in static gives, which no card prints.
const STAND_IN: i32 = 97;

/// The colors as the cards say them after "is": "black", "white and blue", "colorless", "all colors".
pub(super) fn colors_word(colors: &[Color]) -> String {
    if colors.is_empty() {
        return "colorless".to_owned();
    }
    if colors.len() == 5 {
        return "all colors".to_owned();
    }
    let names: Vec<&str> = colors.iter().map(|color| color_name(*color)).collect();
    match names.as_slice() {
        [rest @ .., last] if rest.len() >= 2 => format!("{}, and {last}", rest.join(", ")),
        _ => names.join(" and "),
    }
}

/// Adds the wordings of a static ability that sets colors.
pub(super) fn add(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    // The color is said with the other changes of its sentence here; as a part that a join adds to other parts it
    // would say the changes of a land made a creature in an order no card prints (Life and Limb).
    if in_parts() {
        return;
    }
    let Ability::Static {
        affected,
        mods,
        condition,
        defining: false,
        from,
    } = ability
    else {
        return;
    };
    let Some(colors) = mods.iter().find_map(|modification| match modification {
        Modification::SetColors(colors) => Some(colors),
        _ => None,
    }) else {
        return;
    };
    if mods
        .iter()
        .filter(|modification| matches!(modification, Modification::SetColors(_)))
        .count()
        != 1
    {
        return;
    }
    let color = colors_word(colors);
    let mut found = Vec::new();
    // "All creatures are black.": a group whose only change is its colors.
    if let (Ref::Each(selector), [_], None) = (affected, mods.as_slice(), condition) {
        if let Some(group) = phrase_text(selector, Form::All) {
            found.push(format!("All {group} are {color}."));
        }
        if let Some(one) = phrase_text(selector, Form::Each) {
            found.push(format!("Each {one} is {color}."));
        }
    }
    let plural = matches!(affected, Ref::Each(_));
    let general = predicates(mods, &color, plural);
    let lands = animated(mods, &color, plural);
    // A land that becomes a creature and is "still a land" is the enchanted permanent only while it is a land: the
    // condition that it is one is in those words.
    let land_condition = *affected == Ref::Attached
        && condition
            .as_ref()
            .and_then(|condition| serde_json::to_value(condition).ok())
            == Some(
                json!({ "Matches": { "subject": "Attached", "selector": [{ "Type": "Land" }] } }),
            );
    let kept = if land_condition {
        None
    } else {
        condition.clone()
    };
    for (said_of, condition) in [(&general, condition.clone()), (&lands, kept)] {
        if said_of.is_empty() {
            continue;
        }
        let stand_in = Ability::Static {
            affected: affected.clone(),
            mods: vec![Modification::ModifyPT {
                power: Amount::Fixed(STAND_IN),
                toughness: Amount::Fixed(STAND_IN),
            }],
            condition,
            defining: false,
            from: *from,
        };
        let verb = if plural { "get" } else { "gets" };
        let said = format!("{verb} +{STAND_IN}/+{STAND_IN}");
        for text in written(&stand_in) {
            if !text.contains(&said) {
                continue;
            }
            for predicate in said_of {
                found.push(sentence(&text, &said, predicate));
            }
        }
    }
    found = texts.absent(found);
    found.sort();
    found.dedup();
    texts.extend(found);
}

/// The stand-in's sentence with its bonus replaced by the predicate; a sentence ended by a quoted ability keeps that
/// ability's period alone.
fn sentence(text: &str, said: &str, predicate: &str) -> String {
    let replaced = text.replacen(said, predicate, 1);
    if predicate.ends_with(".\"") {
        replaced.swap_all(".\".", ".\"")
    } else {
        replaced
    }
}

/// The rank of a change in the words: size, color, types, keywords, abilities in quotes.
fn rank(modification: &Modification) -> u8 {
    match modification {
        Modification::ModifyPT { .. } | Modification::SetPT { .. } => 0,
        Modification::SetColors(_) => 1,
        Modification::AddType(_) | Modification::AddSubtype(_) => 2,
        Modification::AddKeyword(_) => 3,
        Modification::GrantAbility(_) => 4,
        _ => 5,
    }
}

/// The predicates of the changes, joined as the cards join them ("gets +1/+1, is black, and has ..."), in the data's
/// order and in the order of the words.
fn predicates(mods: &[Modification], color: &str, plural: bool) -> Vec<String> {
    let mut sorted = mods.to_vec();
    sorted.sort_by_key(rank);
    let mut found = Vec::new();
    for order in [mods.to_vec(), sorted] {
        if let Some(parts) = parts(&order, color, plural) {
            let text = joined(&parts);
            if !found.contains(&text) {
                found.push(text);
            }
        }
    }
    found
}

/// The parts of the predicate, one for each change and one for a run of keywords; `None` for a change with no part.
fn parts(mods: &[Modification], color: &str, plural: bool) -> Option<Vec<String>> {
    let (is, has, gets) = if plural {
        ("are", "have", "get")
    } else {
        ("is", "has", "gets")
    };
    let mut parts = Vec::new();
    let mut rest = mods;
    while let Some((first, tail)) = rest.split_first() {
        match first {
            Modification::SetColors(_) => parts.push(format!("{is} {color}")),
            Modification::ModifyPT { power, toughness } => {
                let (stats, after) = super::super::stats_text(power, toughness)?;
                parts.push(format!("{gets} {stats}{after}"));
            }
            Modification::AddKeyword(_) => {
                let end = rest
                    .iter()
                    .position(|found| !matches!(found, Modification::AddKeyword(_)))
                    .unwrap_or(rest.len());
                parts.push(format!("{has} {}", granted_text(&rest[..end])?));
                rest = &rest[end..];
                continue;
            }
            Modification::GrantAbility(_) => {
                parts.push(format!(
                    "{has} {}",
                    given_text(std::slice::from_ref(first))?
                ));
            }
            Modification::AddSubtype(subtype) => {
                let (noun, its) = if plural {
                    (plural_subtype(&subtype.0), "their")
                } else {
                    (
                        format!(
                            "{} {}",
                            super::super::super::triggers::article(&subtype.0),
                            subtype.0
                        ),
                        "its",
                    )
                };
                parts.push(format!(
                    "{is} {noun} in addition to {its} other creature types"
                ));
            }
            _ => return None,
        }
        rest = tail;
    }
    Some(parts)
}

/// Two parts joined by "and", more by commas and a last "and".
fn joined(parts: &[String]) -> String {
    match parts {
        [rest @ .., last] if rest.len() >= 2 => format!("{}, and {last}", rest.join(", ")),
        _ => parts.join(" and "),
    }
}

/// A land that becomes a creature of a size and a color, its creature types added and keywords given: "is a 3/3 black
/// Ooze creature with trample. It's still a land.", "are 1/1 green Elf creatures that are still lands"; empty for other
/// changes.
fn animated(mods: &[Modification], color: &str, plural: bool) -> Vec<String> {
    let (mut size, mut creature, mut subtypes, mut keywords) =
        (None, false, Vec::new(), Vec::new());
    for modification in mods {
        match modification {
            Modification::SetPT {
                power: Amount::Fixed(power),
                toughness: Amount::Fixed(toughness),
            } if *power >= 0 && *toughness >= 0 && size.is_none() => {
                size = Some(format!("{power}/{toughness}"));
            }
            Modification::SetColors(colors) if !colors.is_empty() && colors.len() < 5 => {}
            Modification::AddType(CardType::Creature) if !creature => creature = true,
            Modification::AddSubtype(subtype) => subtypes.push(subtype.0.as_str()),
            Modification::AddKeyword(_) => keywords.push(modification.clone()),
            _ => return Vec::new(),
        }
    }
    let Some(size) = size.filter(|_| creature) else {
        return Vec::new();
    };
    let with = if keywords.is_empty() {
        String::new()
    } else {
        match granted_text(&keywords) {
            Some(given) => format!(" with {given}"),
            None => return Vec::new(),
        }
    };
    let types = subtypes.join(" ");
    let types = if types.is_empty() {
        types
    } else {
        format!("{types} ")
    };
    if plural {
        return vec![format!(
            "are {size} {color} {types}creatures{with} that are still lands"
        )];
    }
    let article = super::super::super::triggers::article(&size);
    vec![
        format!("is {article} {size} {color} {types}creature{with}. It's still a land"),
        format!("is {article} {size} {color} {types}creature{with} that's still a land"),
    ]
}
