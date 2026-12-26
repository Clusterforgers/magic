//! Runs of steps the print says as one: a source chosen for a shield that covers the whole turn or sends its damage
//! elsewhere ("Prevent all damage a source of your choice would deal this turn."), and part of a hand revealed for a
//! discard the caster chooses ("Target player reveals three cards from their hand and you choose one of them. That
//! player discards that card."), and tapped creatures a player chooses and pays for one by one.

use super::r9w_shields::chosen_source;
use super::{Effect, Ref, Writer, count_word};
use crate::compile::read::defining::value_text;
use crate::compile::read::selectors::{Form, phrase_text, spec_text};
use crate::cost::{Cost, CostItem};
use crate::modify::Duration;
use crate::refs::{Pred, Selector, TargetSpec, ZoneKind};
use crate::trigger::{ReplaceBy, ReplaceWhen};
use crate::value::Amount;
use mtg_core::card::CardType;

impl Writer<'_> {
    /// The sentences of such a run and the number of effects they cover.
    pub(super) fn clread11_steps(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        self.clread11_source(effects)
            .or_else(|| self.clread11_shown(effects))
            .or_else(|| Self::clread11_untapped(effects))
            .or_else(|| self.clread11_gear(effects))
            .or_else(|| {
                let one = self.clread11_one(effects.first()?)?;
                Some((vec![one], 1))
            })
    }

    /// One step on the source and a target, or a payment of the source's own mana cost: "exchange control of ~ and target
    /// creature", "sacrifice ~ unless you pay its mana cost".
    fn clread11_one(&mut self, effect: &Effect) -> Option<String> {
        match effect {
            Effect::ExchangeControl {
                what,
                duration: Duration::Forever,
            } if what.as_slice() == [Ref::This, Ref::Target(0)] => {
                self.single(&Ref::Target(0)).then_some(())?;
                Some(format!("exchange control of ~ and {}", self.name_target()?))
            }
            Effect::Pay {
                who: Ref::You,
                cost: Cost(cost),
                times: Amount::Fixed(1),
                paid,
                unpaid,
            } if cost.as_slice() == [CostItem::ManaCostOf(Ref::This)] && paid.is_empty() => {
                let itself = matches!(
                    unpaid.as_slice(),
                    [Effect::Sacrifice { who: Ref::You, filter, .. }] if *filter == Selector::this()
                );
                itself.then(|| "sacrifice ~ unless you pay its mana cost".to_owned())
            }
            _ => None,
        }
    }

    /// "Attach any number of Auras and Equipment you control to target creature": permanents of yours chosen for that alone.
    fn clread11_gear(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let [
            Effect::Choose {
                who: Ref::You,
                from: Ref::Each(group),
                count,
                bind,
                rest_as: None,
                differ: None,
            },
            Effect::Attach {
                what: Ref::Bound(chosen),
                to,
                bind: None,
            },
            rest @ ..,
        ] = effects
        else {
            return None;
        };
        let any = count.fixed_min() == Some(0)
            && match &count.max {
                None => true,
                Some(Amount::Count(most)) => most == group,
                Some(_) => false,
            };
        if !any
            || chosen != bind
            || !group.0.contains(&Pred::ControlledBy(Ref::You))
            || reads(rest, bind)
        {
            return None;
        }
        let gear = phrase_text(group, Form::All)?;
        let host = match to {
            Ref::This => "~".to_owned(),
            Ref::Triggering => "it".to_owned(),
            Ref::Target(0) if self.named => "it".to_owned(),
            Ref::Target(0) if self.targets.len() == 1 => self.name_target()?,
            _ => return None,
        };
        Some((vec![format!("attach any number of {gear} to {host}")], 2))
    }

    /// "That player may choose any number of tapped blue creatures they control and pay {4} for each creature chosen this
    /// way. If the player does, untap those creatures."
    fn clread11_untapped(effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let [
            Effect::Choose {
                who: Ref::Triggering,
                from: Ref::Each(group),
                count,
                bind,
                rest_as: None,
                differ: None,
            },
            Effect::Pay {
                who: Ref::Triggering,
                cost: Cost(cost),
                times:
                    Amount::CountOf {
                        of: Ref::Bound(paid_for),
                        filter,
                    },
                paid,
                unpaid,
            },
            ..,
        ] = effects
        else {
            return None;
        };
        let ([CostItem::Mana(mana)], [Effect::Untap { what, .. }]) =
            (cost.as_slice(), paid.as_slice())
        else {
            return None;
        };
        let any = count.fixed_min() == Some(0)
            && matches!(&count.max, None | Some(Amount::Count(_)))
            && !matches!(&count.max, Some(Amount::Count(most)) if most != group);
        let theirs = Pred::ControlledBy(Ref::Triggering);
        if !any
            || paid_for != bind
            || *what != Ref::Bound(bind.clone())
            || !filter.0.is_empty()
            || !unpaid.is_empty()
            || !group.0.contains(&theirs)
            || !group.0.contains(&Pred::Type(CardType::Creature))
        {
            return None;
        }
        let kind = Selector(
            group
                .0
                .iter()
                .filter(|pred| **pred != theirs)
                .cloned()
                .collect(),
        );
        let kind = phrase_text(&kind, Form::Targets)?;
        Some((
            vec![
                format!(
                    "that player may choose any number of {kind} they control and pay {mana} for each creature chosen this way"
                ),
                "If the player does, untap those creatures".to_owned(),
            ],
            2,
        ))
    }

    /// The choice of a source and a shield on its damage this turn.
    fn clread11_source(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let [
            Effect::Choose {
                who: Ref::You,
                from,
                count,
                bind,
                rest_as: None,
                differ: None,
            },
            Effect::Shield {
                when:
                    ReplaceWhen::Damage {
                        to: dealt,
                        source,
                        combat: None,
                    },
                by,
                duration: Duration::UntilEndOfTurn,
            },
            ..,
        ] = effects
        else {
            return None;
        };
        if !count.is_one() || source.0 != [Pred::Is(Ref::Bound(bind.clone()))] {
            return None;
        }
        let chosen = chosen_source(from)?;
        let text = match (by, dealt) {
            (ReplaceBy::Prevent, _) => {
                let to = self.clread11_to(dealt.as_ref())?;
                format!("prevent all damage {chosen} would deal{to} this turn")
            }
            // To a player or permanent the shield names, the next damage is another writer's.
            (
                ReplaceBy::Redirect {
                    to,
                    next: true,
                    optional: false,
                },
                None,
            ) => {
                let to = self.r9w_one(to)?;
                format!(
                    "the next time {chosen} would deal damage this turn, that damage is dealt to {to} instead"
                )
            }
            (
                ReplaceBy::Redirect {
                    to,
                    next: false,
                    optional: false,
                },
                _,
            ) => {
                let dealt = self.clread11_to(dealt.as_ref())?;
                let to = self.r9w_one(to)?;
                format!(
                    "all damage that would be dealt{dealt} this turn by {chosen} is dealt to {to} instead"
                )
            }
            _ => return None,
        };
        Some((vec![text], 2))
    }

    /// " to you", or nothing for damage to anything.
    fn clread11_to(&mut self, dealt: Option<&Ref>) -> Option<String> {
        match dealt {
            None => Some(String::new()),
            Some(dealt) => Some(format!(" to {}", self.r9w_one(dealt)?)),
        }
    }

    /// Cards a player picks from their hand and reveals, and the one of them the caster has that player discard.
    fn clread11_shown(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let [
            Effect::Choose {
                who,
                from: Ref::Each(hand),
                count,
                bind,
                rest_as: None,
                differ: None,
            },
            Effect::Reveal {
                what: Ref::Bound(shown),
            },
            Effect::Discard {
                who: discards,
                count: Amount::Fixed(1),
                random: false,
                filter: Some(Selector(filter)),
                by: Some(Ref::You),
                optional: false,
                bind: None,
            },
            ..,
        ] = effects
        else {
            return None;
        };
        let theirs = [Pred::In(ZoneKind::Hand), Pred::OwnedBy(who.clone())];
        if who != discards
            || shown != bind
            || hand.0 != theirs
            || *filter != [Pred::Is(Ref::Bound(bind.clone()))]
            || count.max.as_ref() != Some(&count.min)
        {
            return None;
        }
        let number = match &count.min {
            Amount::X => Some("X".to_owned()),
            Amount::Fixed(number) if *number > 1 => {
                Some(count_word(u32::try_from(*number).ok()?)?.to_owned())
            }
            Amount::Fixed(_) => return None,
            _ => None,
        };
        let equal = match number {
            None => Some(value_text(&count.min)?),
            Some(_) => None,
        };
        let who = match who {
            Ref::Target(0) => self.name_target()?,
            Ref::Triggering | Ref::TriggeringPlayer => "that player".to_owned(),
            _ => return None,
        };
        let mut sentences = match (number, equal) {
            (Some(number), _) => vec![format!(
                "{who} reveals {number} cards from their hand and you choose one of them"
            )],
            (None, Some(equal)) => vec![
                format!("{who} reveals a number of cards from their hand equal to {equal}"),
                "You choose one of them".to_owned(),
            ],
            (None, None) => return None,
        };
        sentences.push("That player discards that card".to_owned());
        Some((sentences, 3))
    }
}

/// Whether a later step reads the name.
fn reads(effects: &[Effect], name: &str) -> bool {
    serde_json::to_value(effects).map_or(true, |steps| {
        steps
            .to_string()
            .contains(&serde_json::json!({ "Bound": name }).to_string())
    })
}

/// "attach target Equipment you control to up to one target creature you control": one target attached to a second that
/// may be none.
pub(super) fn clread11_attached(targets: &[TargetSpec], effects: &[Effect]) -> Option<String> {
    let [
        Effect::Attach {
            what: Ref::Target(0),
            to: Ref::Target(1),
            bind: None,
        },
    ] = effects
    else {
        return None;
    };
    let [attached, host] = targets else {
        return None;
    };
    let up_to_one = attached.bounds.is_one()
        && host.bounds.fixed_min() == Some(0)
        && host.bounds.max == Some(Amount::one());
    up_to_one.then_some(())?;
    Some(format!(
        "attach {} to {}",
        spec_text(attached)?,
        spec_text(host)?
    ))
}
