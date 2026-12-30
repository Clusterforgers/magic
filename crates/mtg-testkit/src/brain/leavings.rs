//! What a creature leaves behind when it dies: the card it draws, the tokens it makes, itself again. A fight that costs it
//! costs its side that much less.

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::{Amount, CounterKind, StatKind};
use mtg_engine::keywords::keywords_of;

use super::aim;
use super::eval::creature_value;
use super::seen::{Body, Seen};

/// The share of its worth a creature that comes back keeps.
const BACK: f64 = 0.7;
/// A 1/1 flying Spirit, as [`aim::use_worth`] counts tokens.
const SPIRIT: f64 = 2.5;

/// What the controller of `body` gets when it dies.
pub fn leavings(seen: &Seen<'_>, body: &Body) -> f64 {
    let counters = |kind: &CounterKind| {
        let object = seen.state().object(body.id);
        let permanent = object.and_then(|object| object.permanent());
        permanent.map_or(0, |permanent| permanent.counters_of(kind))
    };
    let kept = keywords_of(seen.state(), body.id)
        .into_iter()
        .map(|keyword| match keyword {
            Keyword::Undying if counters(&CounterKind::PlusOnePlusOne) == 0 => creature_value(body),
            Keyword::Persist if counters(&CounterKind::MinusOneMinusOne) == 0 => {
                BACK * creature_value(body)
            }
            Keyword::Afterlife(n) => SPIRIT * f64::from(*n),
            _ => 0.0,
        });
    let rules = seen.card(body.id).map_or(0.0, |card| {
        let rules = card.rules.iter().filter(|rule| of_death(rule, body));
        rules.map(|rule| left_by(rule, body).max(0.0)).sum()
    });
    kept.sum::<f64>() + rules
}

/// Whether `rule` triggers as `body` itself dies.
fn of_death(rule: &Ability, body: &Body) -> bool {
    let Ability::Triggered {
        when: TriggerPattern::ZoneChange { what, from, to },
        ..
    } = rule
    else {
        return false;
    };
    let leaves = *from == Some(ZoneKind::Battlefield)
        && !matches!(to, Some(to) if *to != ZoneKind::Graveyard);
    leaves && names(what, body)
}

/// Whether `what` is `body` as the rule's own source, as far as its types tell.
fn names(what: &Selector, body: &Body) -> bool {
    let fits = |pred: &Pred| match pred {
        Pred::This => true,
        Pred::Type(kind) => body.chars.types.contains(*kind),
        Pred::Not(other) => match other.as_ref() {
            Pred::Subtype(kind) => !body.chars.subtypes.iter().any(|held| held == kind),
            Pred::Token => body.mana_value > 0,
            _ => false,
        },
        _ => false,
    };
    what.0.contains(&Pred::This) && what.0.iter().all(fits)
}

/// What the trigger `rule` brings the controller of `body`, tokens by their number.
fn left_by(rule: &Ability, body: &Body) -> f64 {
    let more = rule.effects().iter().map(|effect| match effect {
        Effect::CreateToken {
            who, token, count, ..
        } if *who == Ref::You => {
            let number = match count {
                Amount::Stat {
                    of: Ref::This,
                    stat: StatKind::Power,
                } => f64::from(body.power().max(0)),
                count => aim::size(count),
            };
            (number - 1.0) * aim::token_worth(token)
        }
        _ => 0.0,
    });
    aim::use_worth(rule) + more.sum::<f64>()
}

#[cfg(test)]
mod tests {
    //! Goal: what a creature leaves when it dies is read from its keywords and from its own death triggers, by the body
    //! it dies with, and from nothing else it does.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::corpus::card;
    use crate::scenario::{Scenario, ready, with_counters};

    /// What `name` leaves, with `counters` on it, and what it is worth as a creature.
    fn left(name: &str, counters: Option<(CounterKind, u32)>) -> (f64, f64) {
        let mut one = ready(card(name).unwrap());
        if let Some((kind, number)) = counters {
            one = with_counters(one, kind, number);
        }
        let engine = Scenario::new(2).battlefield(0, [one]).build().unwrap();
        let seen = Seen::new(engine.state(), PlayerId(0));
        let body = seen.bodies().into_iter().next().unwrap();
        (leavings(&seen, &body), creature_value(&body))
    }

    #[rstest]
    #[case::nothing("Grizzly Bears", None, 0.0)]
    #[case::a_card("Solemn Simulacrum", None, 2.0)]
    #[case::two_spirits("Ministrant of Obligation", None, 2.0 * SPIRIT)]
    #[case::as_many_as_its_power("Termagant Swarm", Some((CounterKind::PlusOnePlusOne, 3)), 6.0)]
    #[case::what_any_death_brings("Blood Artist", None, 0.0)]
    fn the_trigger_of_its_death_is_read(
        #[case] name: &str,
        #[case] counters: Option<(CounterKind, u32)>,
        #[case] leaves: f64,
    ) {
        let (left, _) = left(name, counters);
        assert!((left - leaves).abs() < 1e-9, "{name} leaves {left}");
    }

    #[rstest]
    #[case::undying("Young Wolf", CounterKind::PlusOnePlusOne, 1.0)]
    #[case::persist("Kitchen Finks", CounterKind::MinusOneMinusOne, BACK)]
    fn it_comes_back_once(#[case] name: &str, #[case] spent: CounterKind, #[case] share: f64) {
        let (whole, worth) = left(name, None);
        assert!(
            (whole - share * worth).abs() < 1e-9,
            "{name} leaves {whole} of {worth}"
        );
        assert!(left(name, Some((spent, 1))).0.abs() < 1e-9);
    }
}
