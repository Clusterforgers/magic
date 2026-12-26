//! gn1q: rules of the game the other writers do not word: triggered abilities of the equipped creature, of a permanent
//! you control but don't own or of "a Shaman or another Wizard you control" triggering an additional time, and a
//! permanent tapped for mana producing twice or three times as much.

use mtg_core::card::CardType;

use super::amounts::count_word;
use super::selectors::{Form, phrase_text};
use super::triggers::article;
use crate::modify::{GameRule, ManaChange};
use crate::refs::{Pred, Ref, Selector};

/// What "a triggered ability of" names for the sources: "equipped creature", "a permanent you control but don't own",
/// "a Shaman or another Wizard you control".
fn sources(source: &Selector) -> Vec<String> {
    let you = Pred::ControlledBy(Ref::You);
    match source.0.as_slice() {
        [Pred::Type(CardType::Creature), Pred::Is(Ref::Attached)] => {
            vec![
                "equipped creature".to_owned(),
                "enchanted creature".to_owned(),
            ]
        }
        [mine, Pred::Not(owned)] if *mine == you && **owned == Pred::OwnedBy(Ref::You) => {
            vec!["a permanent you control but don't own".to_owned()]
        }
        // "a Shaman or another Wizard": either the one kind, or the other kind and not the card itself.
        [Pred::AnyOf(either), mine] if *mine == you => {
            let [Pred::Subtype(one), Pred::Not(both)] = either.as_slice() else {
                return Vec::new();
            };
            let Pred::AnyOf(nots) = both.as_ref() else {
                return Vec::new();
            };
            let [Pred::Not(kind), Pred::Not(other)] = nots.as_slice() else {
                return Vec::new();
            };
            let (Pred::Subtype(two), Pred::Other) = (kind.as_ref(), other.as_ref()) else {
                return Vec::new();
            };
            vec![format!(
                "{} {} or another {} you control",
                article(&one.0),
                one.0,
                two.0
            )]
        }
        _ => Vec::new(),
    }
}

/// "twice", "three times": how many times as much mana.
fn times(by: u32) -> Option<String> {
    match by {
        2 => Some("twice".to_owned()),
        many if many > 2 => Some(format!("{} times", count_word(many)?)),
        _ => None,
    }
}

/// The sentences of the rule; empty for any rule these sentences do not say.
pub(super) fn gn1q_rule_texts(rule: &GameRule) -> Vec<String> {
    match rule {
        GameRule::TriggerAgain {
            cause: None,
            source: Some(source),
        } => sources(source)
            .into_iter()
            .map(|whose| {
                format!(
                    "If a triggered ability of {whose} triggers, that ability triggers an additional time"
                )
            })
            .collect(),
        GameRule::ManaProduced {
            what,
            who: Ref::You,
            change: ManaChange::Times(by),
        } => {
            let Some(times) = times(*by) else {
                return Vec::new();
            };
            let tapped = if what.0.is_empty() {
                Some("a permanent".to_owned())
            } else {
                phrase_text(what, Form::Subject).map(|one| format!("{} {one}", article(&one)))
            };
            tapped
                .map(|tapped| {
                    format!(
                        "If you tap {tapped} for mana, it produces {times} as much of that mana instead"
                    )
                })
                .into_iter()
                .collect()
        }
        rule => super::clread27_loyalty::clread27_loyalty_rule(rule)
            .into_iter()
            .collect(),
    }
}
