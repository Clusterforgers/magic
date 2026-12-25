//! Keywords shared by a group, said of the first and carried to the others: "As long as a card exiled with ~ has flying,
//! ~ has flying. The same is true for first strike and haste.", also with the group last, and "creatures you control
//! gain flying until end of turn if a creature you control has flying. The same is true for ...". The change itself is
//! written by the other writers, with the first keyword alone in the place of the list.

use mtg_core::card::CardType;

use super::selectors::keyword_text;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::keyword::Keyword;
use crate::modify::Modification;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::CounterKind;

/// Adds the wordings of an ability whose last or only change gives keywords of a group.
pub(super) fn clread13_same_is_true(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let mut plain = ability.clone();
    let (change, lasting) = match &mut plain {
        Ability::Static {
            mods, condition, ..
        } if condition.is_none() => (mods, false),
        Ability::Triggered { effects, .. } | Ability::Activated { effects, .. } => {
            match effects.last_mut() {
                Some(Effect::Continuous { mods, .. }) => (mods, true),
                _ => return,
            }
        }
        _ => return,
    };
    let [Modification::KeywordsOf { from, keywords }] = change.as_slice() else {
        return;
    };
    let (Ref::Each(group), [first, others @ ..]) = (from.as_ref(), keywords.as_slice()) else {
        return;
    };
    let Some(others) = others.iter().map(shared).collect::<Option<Vec<_>>>() else {
        return;
    };
    // A quality of the first keyword is not said, so it has none.
    let (Some(word), Some(list)) = (keyword_text(first), listed(&others)) else {
        return;
    };
    let conditions = has(group, &word);
    let first = first.clone();
    *change = vec![Modification::AddKeyword(first)];
    let mut said = written(&plain);
    // A card says a keyword of its own as that keyword alone, so the sentence has no writer.
    if let Ability::Static {
        affected: Ref::This,
        defining: false,
        from: ZoneKind::Battlefield,
        ..
    } = &plain
    {
        said.push(format!("~ has {word}."));
    }
    for text in &said {
        let Some(text) = text.strip_suffix('.') else {
            continue;
        };
        for condition in &conditions {
            let tail = format!("The same is true for {list}.");
            let mut made = Vec::new();
            if lasting {
                made.push(format!("{text} if {condition}. {tail}"));
            } else {
                made.push(format!("As long as {condition}, {}. {tail}", lower(text)));
                made.push(format!("{text} as long as {condition}. {tail}"));
            }
            for text in made {
                if !texts.contains(&text) {
                    texts.push(text);
                }
            }
        }
    }
}

/// The text as it stands inside a sentence.
fn lower(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// The words of a keyword carried to: one with qualities is said without them when it means all of them.
fn shared(keyword: &Keyword) -> Option<String> {
    match keyword {
        Keyword::Landwalk(Selector(any)) if any.is_empty() => Some("landwalk".to_owned()),
        Keyword::Protection(Selector(any)) if any.is_empty() => Some("protection".to_owned()),
        Keyword::Protection(_) => None,
        other => keyword_text(other),
    }
}

/// "first strike", "first strike and haste", "first strike, haste, and trample".
fn listed(words: &[String]) -> Option<String> {
    match words {
        [] => None,
        [one] => Some(one.clone()),
        [one, two] => Some(format!("{one} and {two}")),
        [many @ .., last] => Some(format!("{}, and {last}", many.join(", "))),
    }
}

/// The condition that one of the group has the keyword, in each of its wordings; empty for a group without words.
fn has(group: &Selector, word: &str) -> Vec<String> {
    let mut left: Vec<&Pred> = group.0.iter().collect();
    let mut take = |wanted: &Pred| {
        let at = left.iter().position(|pred| *pred == wanted);
        at.map(|at| left.remove(at)).is_some()
    };
    let creature = take(&Pred::Type(CardType::Creature));
    if take(&Pred::In(ZoneKind::Exile)) {
        if take(&Pred::ExiledWith(Ref::This)) {
            let kind = if creature { "creature card" } else { "card" };
            return whole(
                &left,
                ["~", "it", "this creature"]
                    .map(|by| format!("a {kind} exiled with {by} has {word}")),
            );
        }
        let [Pred::HasCounter(counter)] = left.as_slice() else {
            return Vec::new();
        };
        let (CounterKind::Other(counter), true) = (counter, creature) else {
            return Vec::new();
        };
        let article = if counter.starts_with(['a', 'e', 'i', 'o', 'u']) {
            "an"
        } else {
            "a"
        };
        return vec![format!(
            "an exiled creature card with {article} {counter} counter on it has {word}"
        )];
    }
    if !creature {
        return Vec::new();
    }
    if take(&Pred::In(ZoneKind::Graveyard)) {
        if take(&Pred::OwnedBy(Ref::You)) {
            return whole(
                &left,
                [
                    format!("a creature card in your graveyard has {word}"),
                    format!("a creature card with {word} is in your graveyard"),
                ],
            );
        }
        return whole(
            &left,
            [format!("a creature card with {word} is in a graveyard")],
        );
    }
    if take(&Pred::ControlledBy(Ref::You)) {
        return whole(
            &left,
            [
                format!("a creature you control has {word}"),
                format!("you control a creature with {word}"),
            ],
        );
    }
    Vec::new()
}

/// The wordings when nothing of the group is left unsaid.
fn whole<const N: usize>(left: &[&Pred], said: [String; N]) -> Vec<String> {
    if left.is_empty() {
        said.into()
    } else {
        Vec::new()
    }
}
