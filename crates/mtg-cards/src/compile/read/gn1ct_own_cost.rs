//! gn1ct: a keyword whose cost is each card's own mana cost, given to cards outside the battlefield for good or for a
//! turn: "Each creature card in your graveyard has scavenge. The scavenge cost is equal to its mana cost.", "Target
//! instant or sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana
//! cost.", "The escape cost is equal to the card's mana cost plus exile three other cards from your graveyard." The
//! grant is written as a twin that gives flying, then the keyword's name and the sentence of its cost.

use super::render::capitalize;
use super::selectors::{Form, phrase_text};
use crate::ability::Ability;
use crate::cost::{Cost, CostItem};
use crate::effect::Effect;
use crate::keyword::Keyword;
use crate::modify::Modification;
use crate::refs::{Pred, Ref};
use crate::value::Amount;

/// The name of a keyword whose cost a card's own mana cost can be, with that cost.
fn named(keyword: &Keyword) -> Option<(&'static str, &Cost)> {
    Some(match keyword {
        Keyword::Flashback(cost) => ("flashback", cost),
        Keyword::Escape(cost) => ("escape", cost),
        Keyword::Encore(cost) => ("encore", cost),
        Keyword::Embalm(cost) => ("embalm", cost),
        Keyword::Eternalize(cost) => ("eternalize", cost),
        Keyword::Scavenge(cost) => ("scavenge", cost),
        Keyword::Madness(cost) => ("madness", cost),
        Keyword::Unearth(cost) => ("unearth", cost),
        Keyword::Harmonize(cost) => ("harmonize", cost),
        Keyword::Disturb(cost) => ("disturb", cost),
        Keyword::Replicate(cost) => ("replicate", cost),
        Keyword::Miracle(cost) => ("miracle", cost),
        Keyword::Foretell(cost) => ("foretell", cost),
        _ => return None,
    })
}

/// "three other cards from your graveyard": the cards an escape cost exiles beside the mana cost.
fn exiled_others(item: &CostItem) -> Option<String> {
    let CostItem::ExileFromGraveyard {
        filter,
        any_player: false,
        count: Amount::Fixed(count),
    } = item
    else {
        return None;
    };
    (filter.0 == [Pred::Other]).then_some(())?;
    let count = u32::try_from(*count).ok().filter(|count| *count > 1)?;
    Some(format!(
        "{} other cards from your graveyard",
        super::amounts::count_word(count)?
    ))
}

/// The sentences after the grant that say the cost: "The flashback cost is equal to its mana cost", "Its encore cost is
/// equal to its mana cost", "The escape cost is equal to the card's mana cost plus exile three other cards from your
/// graveyard"; none for any other cost.
fn cost_sentences(name: &str, cost: &Cost) -> Vec<String> {
    let plus = match cost.0.as_slice() {
        [CostItem::OwnManaCost] => String::new(),
        [CostItem::OwnManaCost, other] => match exiled_others(other) {
            Some(others) => format!(" plus exile {others}"),
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let mut sentences = Vec::new();
    for whose in ["its", "that card's", "the card's"] {
        for head in [format!("The {name} cost"), format!("Its {name} cost")] {
            sentences.push(format!("{head} is equal to {whose} mana cost{plus}"));
        }
    }
    sentences
}

/// The one keyword with a cost read off the card that the changes give, with its name and cost sentences.
fn given(mods: &[Modification]) -> Option<(&'static str, Vec<String>)> {
    let [Modification::AddKeyword(keyword)] = mods else {
        return None;
    };
    let (name, cost) = named(keyword)?;
    let sentences = cost_sentences(name, cost);
    (!sentences.is_empty()).then_some((name, sentences))
}

/// The keywords the twins give in place of the keyword, as they are written: flying, and a keyword the writer of
/// cards in a graveyard knows.
fn twins() -> [(Keyword, &'static str); 2] {
    let nine = "{9}".parse().map_or_else(|_| Cost(Vec::new()), Cost::mana);
    [
        (Keyword::Flying, "flying"),
        (Keyword::Cycling(nine), "cycling {9}"),
    ]
}

/// The wordings of a group of cards outside the battlefield said as each card, beside the group: "each instant and
/// sorcery card in your graveyard gains" for "instant and sorcery cards from your graveyard gain".
fn each_forms(text: &str, affected: Option<&Ref>) -> Vec<String> {
    let mut found = vec![text.to_owned()];
    if let Some(Ref::Each(selector)) = affected
        && let (Some(all), Some(count)) = (
            phrase_text(selector, Form::All),
            phrase_text(selector, Form::Count),
        )
    {
        for (many, one) in [("have", "has"), ("gain", "gains")] {
            for (from, to) in [
                (
                    capitalize(&format!("{all} {many} ")),
                    format!("Each {count} {one} "),
                ),
                (format!(", {all} {many} "), format!(", each {count} {one} ")),
            ] {
                if text.contains(&from) {
                    found.push(text.replacen(&from, &to, 1));
                }
            }
        }
    }
    // A spell you control on the stack is one you cast: "Each Saga spell you cast has replicate".
    let cast: Vec<String> = found
        .iter()
        .filter(|text| text.contains(" spell you control") || text.contains(" spells you control"))
        .map(|text| {
            text.replace(" spell you control", " spell you cast")
                .replace(" spells you control", " spells you cast")
        })
        .collect();
    found.extend(cast);
    // The cards the grant names are "in your graveyard", whatever a cost says before them: each place in turn.
    let inside: Vec<String> = found
        .iter()
        .flat_map(|text| {
            text.match_indices(" from your graveyard")
                .map(|(at, words)| {
                    format!(
                        "{} in your graveyard{}",
                        &text[..at],
                        &text[at + words.len()..]
                    )
                })
        })
        .collect();
    found.extend(inside);
    found
}

/// Adds the wordings of a static ability or an ability whose last effect gives such a keyword: the twins' wordings with
/// the keyword's name in place of theirs and the sentence of its cost after the grant.
pub(super) fn gn1ct_own_cost_wordings(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let (found, affected) = match ability {
        Ability::Static { mods, affected, .. } => (given(mods), Some(affected)),
        Ability::Spell { effects, .. }
        | Ability::Triggered { effects, .. }
        | Ability::Activated { effects, .. }
        | Ability::Loyalty { effects, .. } => match effects.last() {
            Some(Effect::Continuous { mods, affected, .. }) => (given(mods), Some(affected)),
            _ => (None, None),
        },
        _ => (None, None),
    };
    let Some((name, sentences)) = found else {
        return;
    };
    let mut more = Vec::new();
    for (keyword, words) in twins() {
        let mut twin = ability.clone();
        match &mut twin {
            Ability::Static { mods, .. } => *mods = vec![Modification::AddKeyword(keyword)],
            Ability::Spell { effects, .. }
            | Ability::Triggered { effects, .. }
            | Ability::Activated { effects, .. }
            | Ability::Loyalty { effects, .. } => {
                if let Some(Effect::Continuous { mods, .. }) = effects.last_mut() {
                    *mods = vec![Modification::AddKeyword(keyword)];
                }
            }
            _ => {}
        }
        for text in written(&twin)
            .iter()
            .flat_map(|text| each_forms(text, affected))
        {
            let text = text.trim_end_matches('.');
            // The grant is the last sentence: its keyword is the last of the twin's.
            let Some(at) = text.rfind(words) else {
                continue;
            };
            let rest = &text[at + words.len()..];
            if rest.contains(". ") {
                continue;
            }
            for sentence in &sentences {
                more.push(format!("{}{name}{rest}. {sentence}.", &text[..at]));
            }
        }
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
