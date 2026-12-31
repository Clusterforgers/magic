//! The words of the triggers a keyword adds, as its reminder text says them: no line of a card spells them out, and the
//! rules behind them hold steps and names a player never reads.

use crate::ability::Ability;
use crate::compile::{render_cost, table_words};
use crate::did::Action;
use crate::effect::{Destination, Effect};
use crate::modify::Modification;
use crate::printed_lines::effect_start;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::spend::ManaLasts;
use crate::trigger::TriggerPattern;
use crate::value::{Amount, CastWay, Condition, CounterKind, PaidKeyword, StatKind};

/// What the trigger of a keyword does, `~` for the name of its source; `None` for any other ability.
#[expect(clippy::too_many_lines, reason = "one arm for each keyword")]
pub fn keyword_words(when: &TriggerPattern, effects: &[Effect]) -> Option<String> {
    let said = match effects {
        [
            Effect::CopySpell {
                what: Ref::This,
                count,
                ..
            },
        ] => return copies(count),
        [
            Effect::CreateToken {
                count: Amount::KeywordPaid(paid),
                ..
            },
        ] => match paid {
            PaidKeyword::Offspring => "Create a token that's a copy of ~, except it's 1/1.",
            PaidKeyword::Squad => {
                "Create a token that's a copy of ~ for each time you paid its squad cost."
            }
            _ => return None,
        },
        [
            Effect::CreateToken {
                bind: Some(name), ..
            },
            Effect::Attach {
                what: Ref::This, ..
            },
        ] if name == "germ" => {
            let token = alone(&effects[..1])?;
            return Some(format!(
                "{}, then attach ~ to it.",
                token.trim_end_matches('.')
            ));
        }
        [
            Effect::CreateToken {
                bind: Some(name), ..
            },
            Effect::DelayedTrigger { .. },
        ] if name == "warriors" => {
            let tokens = match effects.first()? {
                Effect::CreateToken { count, .. } if count.fixed().is_none() => format!(
                    "Create a number of 1/1 red Warrior creature tokens equal to {}, tapped and attacking.",
                    crate::read::amount_words(count)?
                ),
                _ => alone(&effects[..1])?,
            };
            return Some(format!(
                "{tokens} Sacrifice them at the beginning of the next end step."
            ));
        }
        [
            Effect::CreateToken {
                who: Ref::Promised, ..
            },
            done,
        ] if logs(done, Action::GaveGift) => {
            let mut token = effects[..1].to_vec();
            if let Some(Effect::CreateToken { who, .. }) = token.first_mut() {
                *who = Ref::You;
            }
            let token = alone(&token)?;
            let token = token.strip_prefix("Create ")?;
            return Some(format!(
                "The opponent you promised the gift creates {token}"
            ));
        }
        [
            Effect::CopyCard {
                what: Ref::This,
                bind,
                ..
            },
            Effect::CastFromZone { .. },
        ] if bind == "copy of the encoded card" => {
            "Copy the encoded card. You may cast the copy without paying its mana cost."
        }
        [
            Effect::CastFromZone {
                what: Ref::This,
                way: Some(way),
                ..
            },
        ] => match way {
            CastWay::Madness => {
                "You may cast ~ for its madness cost. If you don't, put it into your graveyard."
            }
            CastWay::Miracle => "You may cast ~ for its miracle cost.",
            CastWay::Suspend => {
                "You may play ~ without paying its mana cost. If you don't, it remains exiled."
            }
            _ => return None,
        },
        [
            Effect::PutCounters { count, .. },
            Effect::If { condition, .. },
        ] if gives_away(condition) => {
            return Some(format!(
                "Put {} on target creature. If that's another creature, it gains the abilities ~ lists after backup until end of turn.",
                counters(count)?
            ));
        }
        [Effect::PutCounters { .. }, Effect::Pay { paid, .. }]
            if paid
                .iter()
                .any(|done| logs(done, Action::PaidCumulativeUpkeep)) =>
        {
            "Put an age counter on ~, then sacrifice it unless you pay its upkeep cost for each age counter on it."
        }
        [Effect::ExileUntil { .. }, Effect::Choose { bind, .. }, ..] if bind == "r122_land" => {
            "Exile cards from the top of your library until you exile a nonland card with lesser mana value than ~. You may cast it without paying its mana cost. Put the exiled cards on the bottom of your library in a random order."
        }
        [Effect::DelayedTrigger { effects, .. }] if given_up(effects) => {
            "Sacrifice ~ at end of combat."
        }
        [
            Effect::Choose {
                from: Ref::This,
                bind,
                ..
            },
            Effect::DelayedTrigger { .. },
        ] if bind == "flashed in" => "Sacrifice ~ at the beginning of the next cleanup step.",
        [Effect::May { effects, .. }] => return offered(when, effects),
        [
            Effect::Pay {
                cost, paid, unpaid, ..
            },
        ] => {
            let cost = render_cost(cost)?;
            if paid.iter().any(|done| logs(done, Action::PaidEcho)) {
                return Some(format!("Sacrifice ~ unless you pay {}.", bare_cost(&cost)));
            }
            if !(from_graveyard(paid) && from_graveyard(unpaid)) {
                return None;
            }
            return Some(format!(
                "You may {}. If you do, return ~ from your graveyard to your hand. Otherwise, exile ~.",
                to_pay(&cost)
            ));
        }
        [
            Effect::AddMana {
                times,
                lasts: ManaLasts::Combat,
                ..
            },
            done,
        ] if logs(done, Action::Firebent) => {
            return Some(match times.fixed() {
                Some(times @ 1..=5) => format!(
                    "Add {}. This mana lasts until end of combat.",
                    "{R}".repeat(times as usize)
                ),
                _ => "Add {R} for each point of its firebending. This mana lasts until end of combat."
                    .to_owned(),
            });
        }
        [Effect::Continuous { affected, mods, .. }] => return grown(when, affected, mods),
        [Effect::If { then, .. }] => match (when, then.as_slice()) {
            (
                TriggerPattern::StepBegins { .. },
                [
                    Effect::RemoveCounters {
                        from: Ref::This,
                        counter: Some(CounterKind::Other(name)),
                        ..
                    },
                ],
            ) if name == "fade" => "Remove a fade counter from ~. If you can't, sacrifice it.",
            (
                TriggerPattern::BecomesBlocked { .. },
                [
                    Effect::Continuous {
                        affected: Ref::This,
                        mods,
                        ..
                    },
                ],
            ) => {
                let [
                    Modification::ModifyPT {
                        power: Amount::Times { by, .. },
                        ..
                    },
                ] = mods.as_slice()
                else {
                    return None;
                };
                return Some(format!(
                    "~ gets +{by}/+{by} until end of turn for each creature blocking it beyond the first."
                ));
            }
            _ => return None,
        },
        [Effect::Haunt { .. }] => "Exile ~ haunting target creature.",
        [Effect::Fabricate { count }] => {
            let servos = match count.fixed()? {
                1 => "a 1/1 colorless Servo artifact creature token".to_owned(),
                many => format!(
                    "{} 1/1 colorless Servo artifact creature tokens",
                    number(many)
                ),
            };
            return Some(format!("Put {} on ~ or create {servos}.", counters(count)?));
        }
        [Effect::Renown { count }] => {
            return Some(format!(
                "Put {} on ~ and it becomes renowned.",
                counters(count)?
            ));
        }
        [
            Effect::LookAtTop { count, .. },
            Effect::Choose { bind, .. },
            Effect::ExileHidden { .. },
            ..,
        ] if bind == "hidden" => {
            return Some(format!(
                "Look at the top {} cards of your library, exile one face down, then put the rest on the bottom in a random order.",
                number(count.fixed()?)
            ));
        }
        [Effect::MyriadCopies { .. }, ..] => {
            "For each opponent other than defending player, you may create a token that's a copy of ~ that's tapped and attacking that player or a planeswalker they control. Exile the tokens at end of combat."
        }
        [
            Effect::Move {
                what,
                to: Destination::Battlefield { counters, .. },
                ..
            },
        ] if its_card(what) => {
            let [(counter, 1)] = counters.as_slice() else {
                return None;
            };
            return Some(format!(
                "Return ~ to the battlefield under its owner's control with a {} counter on it.",
                crate::read::counter_words(counter)
            ));
        }
        _ => return None,
    };
    Some(said.to_owned())
}

/// The effects without the log of a keyword action, which does nothing a player sees.
pub fn without_logs(effects: &[Effect]) -> Vec<Effect> {
    let told = |effect: &&Effect| !matches!(effect, Effect::Performed { .. });
    effects.iter().filter(told).cloned().collect()
}

/// The copies a keyword makes of its spell.
fn copies(count: &Amount) -> Option<String> {
    let each = match count {
        Amount::KeywordPaid(PaidKeyword::Casualty | PaidKeyword::Conspire) => {
            return Some("Copy ~. You may choose new targets for the copy.".to_owned());
        }
        Amount::KeywordPaid(PaidKeyword::Replicate) => "time you paid its replicate cost",
        Amount::PermanentsGraved => "permanent put into a graveyard from the battlefield this turn",
        Amount::Triggering => "spell cast before it this turn",
        _ => return None,
    };
    Some(format!(
        "Copy ~ for each {each}. You may choose new targets for the copies."
    ))
}

/// What a keyword says its controller may do.
fn offered(when: &TriggerPattern, effects: &[Effect]) -> Option<String> {
    let said = match effects {
        [
            Effect::PutCounters {
                on: Ref::Target(0),
                count: Amount::Counters { on: Ref::This, .. },
                ..
            },
        ] if matches!(
            when,
            TriggerPattern::ZoneChange {
                from: Some(ZoneKind::Battlefield),
                ..
            }
        ) =>
        {
            "You may put a +1/+1 counter on target artifact creature for each +1/+1 counter that was on ~."
        }
        [Effect::Exploit { .. }] => "You may sacrifice a creature.",
        [
            Effect::Choose { .. },
            Effect::Pair {
                what: Ref::This, ..
            },
        ] => "You may pair ~ with another unpaired creature you control.",
        [
            Effect::Pair {
                what: Ref::This,
                with: Ref::Triggering,
            },
        ] => "You may pair that creature with ~.",
        [
            Effect::CopySpell { .. },
            Effect::Choose { bind, .. },
            Effect::CopySpell { .. },
        ] if bind == "demonstrated" => {
            "You may copy ~. If you do, choose an opponent to also copy it. Players may choose new targets for their copies."
        }
        [
            Effect::Untap {
                what: Ref::Target(0),
            },
            Effect::Rule { .. },
        ] => {
            "You may untap target creature defending player controls. If you do, it blocks ~ this combat if able."
        }
        _ => return None,
    };
    Some(said.to_owned())
}

/// What a keyword's event makes bigger or smaller.
fn grown(when: &TriggerPattern, affected: &Ref, mods: &[Modification]) -> Option<String> {
    let [Modification::ModifyPT { power, toughness }] = mods else {
        return None;
    };
    if *affected == Ref::This && *power == Amount::Players(Ref::Attacked) {
        return Some(
            "~ gets +1/+1 until end of turn for each opponent you attacked this combat.".to_owned(),
        );
    }
    match (when, affected, power, toughness) {
        (TriggerPattern::BecomesBlocked { .. }, Ref::Dealer, Amount::Fixed(p), Amount::Fixed(t)) => {
            Some(format!("The blocking creature gets {p:+}/{t:+} until end of turn."))
        }
        (
            TriggerPattern::Did { action: Action::Enlisted, .. },
            Ref::This,
            Amount::Stat { stat: StatKind::Power, .. },
            Amount::Fixed(0),
        ) => Some(
            "~ gets +X/+0 until end of turn, where X is the power of the creature you tapped to enlist."
                .to_owned(),
        ),
        _ => None,
    }
}

/// Whether `condition` asks for a target of backup that is another creature.
fn gives_away(condition: &Condition) -> bool {
    matches!(condition, Condition::Matches { subject: Ref::Target(0), selector } if selector.0 == [Pred::Other])
}

/// Whether `effect` logs the keyword action.
fn logs(effect: &Effect, of: Action) -> bool {
    matches!(effect, Effect::Performed { action, .. } if *action == of)
}

/// Whether `effects` sacrifice the source alone, by whoever controls it.
fn given_up(effects: &[Effect]) -> bool {
    matches!(effects, [Effect::Sacrifice { who: Ref::ControllerOf(of), filter, .. }]
        if **of == Ref::This && filter.0 == [Pred::Is(Ref::This)])
}

/// Whether the reference is the card of the source in a graveyard.
fn its_card(what: &Ref) -> bool {
    matches!(what, Ref::Each(Selector(preds)) if *preds == [Pred::In(ZoneKind::Graveyard), Pred::This])
}

/// Whether `effects` move the card of the source out of a graveyard, and no more.
fn from_graveyard(effects: &[Effect]) -> bool {
    matches!(effects, [Effect::Move { what, .. } | Effect::Exile { what, .. }] if its_card(what))
}

/// The words of `effects` alone, without an event and without the names they bind.
fn alone(effects: &[Effect]) -> Option<String> {
    let mut effects = effects.to_vec();
    for effect in &mut effects {
        if let Effect::CreateToken { bind, .. } = effect {
            *bind = None;
        }
    }
    let text = table_words(&Ability::Triggered {
        when: TriggerPattern::ZoneChange {
            what: Selector::this(),
            from: None,
            to: Some(ZoneKind::Battlefield),
        },
        intervening_if: None,
        limit: None,
        from: ZoneKind::Battlefield,
        targets: Vec::new(),
        effects,
    })?;
    let mut words = text[effect_start(&text)?..].to_owned();
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    Some(words)
}

/// A cost after "pay": "{2}{B}", "2 life".
fn bare_cost(cost: &str) -> String {
    let lead = cost
        .strip_prefix("Pay ")
        .or_else(|| cost.strip_prefix("pay "));
    lead.unwrap_or(cost).to_owned()
}

/// A cost as something to do: "pay {2}{B}", "sacrifice a creature".
fn to_pay(cost: &str) -> String {
    if cost.starts_with('{') {
        return format!("pay {cost}");
    }
    let mut cost = cost.to_owned();
    if let Some(first) = cost.get_mut(..1) {
        first.make_ascii_lowercase();
    }
    cost
}

/// "a +1/+1 counter", "two +1/+1 counters".
fn counters(count: &Amount) -> Option<String> {
    Some(match count.fixed()? {
        1 => "a +1/+1 counter".to_owned(),
        many => format!("{} +1/+1 counters", number(many)),
    })
}

/// A number as a card writes it: words up to ten.
fn number(count: u32) -> String {
    const WORDS: [&str; 11] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    let word = usize::try_from(count).ok().and_then(|at| WORDS.get(at));
    word.map_or_else(|| count.to_string(), |word| (*word).to_owned())
}
