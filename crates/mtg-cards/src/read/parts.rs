//! The parts an ability is made of besides its effects: triggers, costs, mana, rules, modifications and replacements.

use std::fmt::Write as _;

use super::generic;
use super::phrase::{self, Ctx};
use super::{Step, effects, more, steps, written};
use crate::ability::ActivationKind;
use crate::cost::{Cost, CostItem};
use crate::effect::Produce;
use crate::keyword::Keyword;
use crate::modify::{
    Blocking, CastPermission, CombatQuirk, GameRule, Modification, Prohibited, SpendAs, TapPowerAs,
};
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::spend::{ManaLasts, SpendOn, WhenSpent};
use crate::trigger::{ReplaceBy, ReplaceWhen, Step as TurnStep, TriggerPattern};
use crate::value::Amount;
use mtg_core::mana::ManaType;

/// "{W}{U}": mana types as symbols.
pub(super) fn symbols(types: &[ManaType]) -> String {
    types.iter().fold(String::new(), |mut text, kind| {
        text.push('{');
        text.push(kind.symbol());
        text.push('}');
        text
    })
}

/// Mana an effect adds.
pub(super) fn mana(ctx: &Ctx, produce: &Produce) -> String {
    match produce {
        Produce::Fixed(types) => symbols(types),
        Produce::AnyColor(count) => {
            format!("{} mana of any one color", phrase::amount(ctx, count))
        }
        Produce::OneOf(types) => format!(
            "one mana of {}",
            types
                .iter()
                .map(|kind| format!("{{{}}}", kind.symbol()))
                .collect::<Vec<_>>()
                .join(" or ")
        ),
        Produce::ProducedBy {
            among,
            count,
            colorless,
        } => format!(
            "{count} mana of any {} that {} could produce",
            if *colorless { "type" } else { "color" },
            phrase::a_selector(ctx, among)
        ),
        other => generic::node(ctx, other),
    }
}

/// What the mana may be spent on, how long it stays and what spending it does: "; Spend this mana only to cast creature
/// spells"; nothing for mana without terms.
pub(super) fn mana_terms(
    ctx: &Ctx,
    only: &[SpendOn],
    lasts: ManaLasts,
    when_spent: Option<&WhenSpent>,
) -> String {
    let mut terms = String::new();
    if !only.is_empty() {
        let said = crate::compile::spend_text(only).unwrap_or_else(|| {
            let uses: Vec<String> = only.iter().map(|on| generic::node(ctx, on)).collect();
            format!("only for {}", uses.join(" or "))
        });
        let _ = write!(terms, "; {said}");
    }
    terms += match lasts {
        ManaLasts::Step => "",
        ManaLasts::Combat => "; it stays until end of combat",
        ManaLasts::Turn => "; it stays until end of turn",
    };
    if let Some(when) = when_spent {
        let _ = write!(terms, "; when it is spent: {}", generic::node(ctx, when));
    }
    terms
}

/// A cost: its parts joined by commas.
pub(super) fn cost(ctx: &Ctx, cost: &Cost) -> String {
    if cost.0.is_empty() {
        return "no cost".to_owned();
    }
    cost.0
        .iter()
        .map(|item| cost_item(ctx, item))
        .collect::<Vec<_>>()
        .join(", ")
}

/// "2 cards" or "a card" of a filter: what a cost takes.
fn taken(ctx: &Ctx, count: &Amount, filter: &Selector) -> String {
    let what = phrase::selector(ctx, filter);
    match count {
        Amount::Fixed(1) => format!("a {what}"),
        other => format!("{} {what}s", phrase::amount(ctx, other)),
    }
}

/// One part of a cost.
fn cost_item(ctx: &Ctx, item: &CostItem) -> String {
    written::settle(cost_item_typed(ctx, item), || written::cost(ctx, item))
}

/// [`cost_item`] in the words of the sheet alone.
fn cost_item_typed(ctx: &Ctx, item: &CostItem) -> String {
    match item {
        CostItem::Mana(mana) => mana.to_string(),
        CostItem::Tap => "{T}".to_owned(),
        CostItem::Untap => "{Q}".to_owned(),
        CostItem::PayLife(life @ (Amount::Fixed(_) | Amount::X)) => {
            format!("pay {} life", phrase::amount(ctx, life))
        }
        CostItem::PayLife(life) => format!("pay life equal to {}", phrase::amount(ctx, life)),
        CostItem::SacrificeSelf => "sacrifice this permanent".to_owned(),
        CostItem::ExileSelf => "exile this card".to_owned(),
        CostItem::DiscardSelf => "discard this card".to_owned(),
        CostItem::Sacrifice { filter, count } => format!("sacrifice {}", taken(ctx, count, filter)),
        CostItem::Discard { count, filter } => format!(
            "discard {}",
            filter.as_ref().map_or_else(
                || phrase::counted(ctx, count, "card"),
                |filter| taken(ctx, count, filter)
            )
        ),
        CostItem::Mill(count) => format!("mill {}", phrase::counted(ctx, count, "card")),
        CostItem::Draw(count) => format!("draw {}", phrase::counted(ctx, count, "card")),
        CostItem::DiscardRandom(count) => {
            format!("discard {} at random", phrase::counted(ctx, count, "card"))
        }
        CostItem::PayEnergy(count) => format!("pay {} energy", phrase::amount(ctx, count)),
        CostItem::SpendCounters { counter, count } => format!(
            "spend {} {}",
            phrase::amount(ctx, count),
            phrase::counter_text(counter)
        ),
        CostItem::TapPermanents { filter, count } => {
            format!("tap {} you control", taken(ctx, count, filter))
        }
        CostItem::Clread23TapAlike { filter, count, .. } => {
            format!(
                "tap {} you control that are alike",
                taken(ctx, count, filter)
            )
        }
        CostItem::ExileFromGraveyard {
            filter,
            count,
            any_player,
        } => {
            let whose = if *any_player { "a" } else { "your" };
            format!("exile {} from {whose} graveyard", taken(ctx, count, filter))
        }
        CostItem::ReturnToHand { filter, count } => {
            format!(
                "return {} you control to its owner's hand",
                taken(ctx, count, filter)
            )
        }
        CostItem::ExilePermanents { filter, count } => {
            format!("exile {} you control", taken(ctx, count, filter))
        }
        CostItem::RemoveCounters {
            counter,
            count,
            from,
        } => format!(
            "remove {} {} counter{} from {}",
            phrase::amount(ctx, count),
            counter
                .as_ref()
                .map_or_else(|| "any".to_owned(), phrase::counter_text),
            if *count == Amount::one() { "" } else { "s" },
            from.as_ref().map_or_else(
                || "this permanent".to_owned(),
                |objects| phrase::selector(ctx, objects)
            )
        ),
        CostItem::RemoveCountersAmong {
            counter,
            count,
            from,
        } => format!(
            "remove {} {}counter{} from among {} you control",
            phrase::amount(ctx, count),
            counter.as_ref().map_or_else(String::new, |kind| format!(
                "{} ",
                phrase::counter_text(kind)
            )),
            if *count == Amount::one() { "" } else { "s" },
            phrase::selectors(ctx, from)
        ),
        CostItem::OneOf(options) => options
            .iter()
            .map(|option| cost(ctx, option))
            .collect::<Vec<_>>()
            .join(" or "),
        other => more::cost(ctx, other).unwrap_or_else(|| generic::node(ctx, other)),
    }
}

/// "precombat main phase": a step or phase of the turn by its name.
pub(super) const fn step_name(step: TurnStep) -> &'static str {
    match step {
        TurnStep::Untap => "untap step",
        TurnStep::Upkeep => "upkeep",
        TurnStep::Draw => "draw step",
        TurnStep::Main1 => "precombat main phase",
        TurnStep::Main2 => "postcombat main phase",
        TurnStep::SecondMain => "second main phase",
        TurnStep::End => "end step",
        TurnStep::Cleanup => "cleanup step",
        TurnStep::BeginCombat => "beginning of combat step",
        TurnStep::DeclareAttackers => "declare attackers step",
        TurnStep::DeclareBlockers => "declare blockers step",
        TurnStep::FirstStrikeDamage => "first-strike damage step",
        TurnStep::CombatDamage => "combat damage step",
        TurnStep::EndCombat => "end of combat step",
    }
}

/// "your upkeep", "combat on your turn": the moment a step of the turn begins.
fn step_text(ctx: &Ctx, step: TurnStep, whose: &Ref) -> String {
    // "the upkeep of the controller of ...": a long owner stands after the step.
    let after = matches!(
        whose,
        Ref::ControllerOf(_) | Ref::OwnerOf(_) | Ref::AttachedPlayer
    );
    let owner = phrase::whose(ctx, whose);
    if step == TurnStep::BeginCombat {
        let owner = if whose.is_you() { "your" } else { &owner };
        return format!("combat on {owner} turn");
    }
    let name = step_name(step);
    if after {
        return format!("the {name} of {}", phrase::who(ctx, whose));
    }
    format!("{owner} {name}")
}

/// What a player or an object can't do, as a verb: "cast instant spells"; none for what has no words of its own.
fn prohibited(ctx: &Ctx, action: &Prohibited) -> Option<String> {
    let of = |sources: &Selector| {
        if sources.0.is_empty() {
            String::new()
        } else {
            format!(" of {}", phrase::selectors(ctx, sources))
        }
    };
    Some(match action {
        Prohibited::Activate(sources) => format!(
            "activate abilities{} that aren't mana abilities",
            of(sources)
        ),
        Prohibited::PlayLand => "play lands".to_owned(),
        Prohibited::PlayLands(lands) => {
            format!("play {}", phrase::named_kind(ctx, lands, "land", true))
        }
        Prohibited::Cast {
            filter,
            more_than: None,
            unless: None,
        } => format!("cast {}", phrase::named_kind(ctx, filter, "spell", true)),
        Prohibited::Cast {
            filter,
            more_than: Some(most),
            unless: None,
        } => format!(
            "cast more than {most} {} each turn",
            phrase::named_kind(ctx, filter, "spell", *most != 1)
        ),
        Prohibited::R111CastOrPlay(cards) => format!(
            "cast or play {}",
            phrase::named_kind(ctx, cards, "card", true)
        ),
        _ => return None,
    })
}

/// [`prohibited`] for the actions whose rule the card writer words first, as part of a longer sentence.
fn prohibited_else(ctx: &Ctx, action: &Prohibited) -> Option<String> {
    let of = |sources: &Selector| {
        if sources.0.is_empty() {
            String::new()
        } else {
            format!(" of {}", phrase::selectors(ctx, sources))
        }
    };
    let several = |by: &Selector| {
        by.0.iter().any(|one| matches!(one, Pred::AnyOf(any) if !any.iter().all(|one| matches!(one, Pred::Color(_)))))
    };
    Some(match action {
        Prohibited::BeTargeted(by) | Prohibited::BeCountered(by) if several(by) => return None,
        Prohibited::BeTargeted(by) => format!("be the target of {}", phrase::selectors(ctx, by)),
        Prohibited::BeCountered(by) if by.0.is_empty() => "be countered".to_owned(),
        Prohibited::BeCountered(by) => format!("be countered by {}", phrase::selectors(ctx, by)),
        Prohibited::BeAttachedBy(what) => {
            format!("have {} attached", phrase::selectors(ctx, what))
        }
        Prohibited::PutCounterOf(kind) => {
            format!("have {} counters put on them", phrase::counter_text(kind))
        }
        Prohibited::RemoveCounterOf(kind) => {
            format!("have {} counters removed", phrase::counter_text(kind))
        }
        Prohibited::AttackPlaneswalkers(walkers) => {
            format!("attack {}", phrase::selectors(ctx, walkers))
        }
        Prohibited::Attack { unless } => format!(
            "attack a player or a planeswalker they control unless, with that player as “You”, {}",
            phrase::condition(ctx, unless)
        ),
        Prohibited::R111AttackPlayer { unless } => format!(
            "attack a player unless, with that player as “You”, {}",
            phrase::condition(ctx, unless)
        ),
        Prohibited::ActivateKind { kind, sources } => {
            let (kind, but) = match kind {
                ActivationKind::Any => ("activated", " that aren't mana abilities"),
                ActivationKind::AnyButLoyalty => {
                    ("activated", " that aren't mana or loyalty abilities")
                }
                ActivationKind::Every => ("activated", ", mana abilities included,"),
                ActivationKind::TapCost => ("activated", " with {T} in their costs"),
                ActivationKind::Loyalty => ("loyalty", ""),
                ActivationKind::Equip => ("equip", ""),
                ActivationKind::Cycling => ("cycling", ""),
                ActivationKind::Unearth => ("unearth", ""),
                ActivationKind::Ninjutsu => ("ninjutsu", ""),
                ActivationKind::Mana => ("mana", ""),
                ActivationKind::PowerUp => ("power-up", ""),
                ActivationKind::Exhaust => ("exhaust", ""),
                ActivationKind::Boast => ("boast", ""),
                ActivationKind::R6701Craft => ("craft", ""),
                _ => return None,
            };
            format!("activate {kind} abilities{}{but}", of(sources))
        }
        Prohibited::PayCosts {
            life,
            sacrifice,
            but_mana_abilities,
        } => {
            let mut ways = Vec::new();
            if *life {
                ways.push("pay life".to_owned());
            }
            if let Some(what) = sacrifice {
                ways.push(format!("sacrifice {}", phrase::selectors(ctx, what)));
            }
            format!(
                "{} to cast spells or activate abilities{}",
                ways.join(" or "),
                if *but_mana_abilities {
                    " that aren't mana abilities"
                } else {
                    ""
                }
            )
        }
        _ => return None,
    })
}

/// "players can't cast instant spells": a prohibition, in the words of its fields where it has none of its own.
fn cant(ctx: &Ctx, rule: &GameRule, who: &Ref, action: &Prohibited) -> String {
    if let Prohibited::SkipStep(step) = action {
        return format!(
            "{} the {} step",
            phrase::verb(ctx, who, "skip", ""),
            generic::node(ctx, step)
        );
    }
    let does = prohibited(ctx, action).or_else(|| {
        let json = serde_json::to_value(action).ok()?;
        json.as_str().map(generic::words)
    });
    does.map_or_else(|| generic::node(ctx, rule), |does| cant_do(ctx, who, &does))
}

/// "players can't" before what they can't do.
fn cant_do(ctx: &Ctx, who: &Ref, does: &str) -> String {
    let who = match who {
        Ref::EachPlayer => "players".to_owned(),
        Ref::Opponents => "your opponents".to_owned(),
        other => phrase::who(ctx, other),
    };
    format!("{who} can't {does}")
}

/// The event a triggered ability waits for.
pub(super) fn trigger(ctx: &Ctx, when: &TriggerPattern) -> String {
    written::settle(trigger_typed(ctx, when), || written::trigger(ctx, when))
}

/// [`trigger`] in the words of the sheet alone.
#[allow(clippy::too_many_lines)] // one arm for every shape
fn trigger_typed(ctx: &Ctx, when: &TriggerPattern) -> String {
    match when {
        TriggerPattern::ZoneChange { what, from, to } => {
            zone_change(ctx, &phrase::selector(ctx, what), *from, *to)
        }
        TriggerPattern::Attacks { what } => format!("{} attacks", phrase::selector(ctx, what)),
        TriggerPattern::AttacksAlone { what } => {
            format!("{} attacks alone", phrase::selector(ctx, what))
        }
        TriggerPattern::Blocks { what, blocking } if blocking.0.is_empty() => {
            format!("{} blocks", phrase::selector(ctx, what))
        }
        TriggerPattern::Blocks { what, blocking } => format!(
            "{} blocks one or more {}",
            phrase::selector(ctx, what),
            phrase::selector(ctx, blocking)
        ),
        TriggerPattern::BecomesBlocked { what, by, .. } if by.0.is_empty() => {
            format!("{} becomes blocked", phrase::selector(ctx, what))
        }
        TriggerPattern::BecomesBlocked { what, by, once } => format!(
            "{} becomes blocked by {}{}",
            phrase::selector(ctx, what),
            if *once { "one or more " } else { "" },
            phrase::selector(ctx, by)
        ),
        TriggerPattern::SpellCast { what, by } => {
            let spell = phrase::selector(ctx, what);
            let spell = if what.0.is_empty() {
                "a spell".to_owned()
            } else if spell.ends_with("spell") {
                spell
            } else {
                format!("{spell} spell")
            };
            format!(
                "{} {} {spell}",
                phrase::who(ctx, by),
                if by.is_you() { "cast" } else { "casts" }
            )
        }
        TriggerPattern::DealsDamage { source, to, combat } => format!(
            "{} deals {}damage{}",
            phrase::source(ctx, source),
            match combat {
                Some(true) => "combat ",
                Some(false) => "noncombat ",
                None => "",
            },
            to.as_ref()
                .map_or_else(String::new, |to| format!(" to {}", recipient(ctx, to)))
        ),
        TriggerPattern::LifeGained { who } => phrase::verb(ctx, who, "gain", "life"),
        TriggerPattern::DamagePrevented { who } => format!(
            "damage that would be dealt to {} is prevented",
            phrase::who(ctx, who)
        ),
        TriggerPattern::LifeLost { who } => phrase::verb(ctx, who, "lose", "life"),
        TriggerPattern::Drew {
            who,
            first_in_draw_step,
            ..
        } => {
            let drew = phrase::verb(ctx, who, "draw", "a card");
            match first_in_draw_step {
                Some(true) => format!("{drew} first in a draw step"),
                Some(false) => format!("{drew} other than the first in a draw step"),
                None => drew,
            }
        }
        TriggerPattern::GroupAttacks { what, at_least, .. } => {
            format!("{at_least} or more {} attack", phrase::selectors(ctx, what))
        }
        TriggerPattern::Tapped { what } => {
            format!("{} becomes tapped", phrase::selector(ctx, what))
        }
        TriggerPattern::TappedNotAttacking { what } => {
            format!(
                "{} becomes tapped, if it isn't being declared as an attacker",
                phrase::selector(ctx, what)
            )
        }
        TriggerPattern::Untapped { what, untap_step } => {
            crate::trigger::untapped_words(&phrase::selector(ctx, what), *untap_step)
        }
        TriggerPattern::Chapter { number } => format!("chapter {number}"),
        TriggerPattern::StepBegins { step, whose } => {
            format!("the beginning of {}", step_text(ctx, *step, whose))
        }
        TriggerPattern::State { condition } => phrase::condition(ctx, condition),
        TriggerPattern::AnyOf(options) => options
            .iter()
            .map(|option| trigger(ctx, option))
            .collect::<Vec<_>>()
            .join(" or "),
        TriggerPattern::Batch(inner) => format!("one or more times: {}", trigger(ctx, inner)),
        TriggerPattern::AllPlayers(inner) => {
            format!("{}, counted once for all players", trigger(ctx, inner))
        }
        TriggerPattern::Nth { event, nth } => {
            format!(
                "{} for the {} time each turn",
                trigger(ctx, event),
                ordinal(*nth)
            )
        }
        TriggerPattern::Caused { inner, by, source } => caused(ctx, inner, by.as_ref(), source),
        TriggerPattern::R111AbilityTriggered { cause, of_it } => format!(
            "{} causes a triggered ability{} to trigger",
            trigger(ctx, cause),
            if *of_it { " of it" } else { "" }
        ),
        TriggerPattern::R6701WhileActivating { inner, kind } => {
            format!(
                "{} while you're activating a {kind:?} ability",
                trigger(ctx, inner)
            )
        }
        TriggerPattern::R109WhileCasting { inner, way } => {
            format!(
                "{} while you're casting a spell with {}",
                trigger(ctx, inner),
                format!("{way:?}").to_lowercase()
            )
        }
        other => more::trigger(ctx, other).unwrap_or_else(|| generic::node(ctx, other)),
    }
}

/// What a damage trigger names as hit, one at a time: "a player", "an opponent", "a permanent".
fn recipient(ctx: &Ctx, to: &Ref) -> String {
    match to {
        Ref::EachPlayer => "a player".to_owned(),
        Ref::Opponents => "an opponent".to_owned(),
        Ref::Each(objects) => phrase::a_selector(ctx, objects),
        other => phrase::who(ctx, other),
    }
}

/// "first", "second", ... for the nth time of an event in a turn.
fn ordinal(nth: u32) -> String {
    match nth {
        1 => "first".to_owned(),
        2 => "second".to_owned(),
        3 => "third".to_owned(),
        4 => "fourth".to_owned(),
        5 => "fifth".to_owned(),
        other => format!("{other}th"),
    }
}

/// An event someone caused: who caused it and with what source, when the pattern says.
fn caused(ctx: &Ctx, inner: &TriggerPattern, by: Option<&Ref>, source: &Selector) -> String {
    format!(
        "{}, caused by {}{}",
        trigger(ctx, inner),
        by.map_or_else(
            || "a spell or ability".to_owned(),
            |who| phrase::who(ctx, who)
        ),
        if source.is_empty() {
            String::new()
        } else {
            format!(" with {}", phrase::source(ctx, source))
        }
    )
}

/// An object changing zones, by where it came from and where it went.
fn zone_change(_: &Ctx, what: &str, from: Option<ZoneKind>, to: Option<ZoneKind>) -> String {
    match (from, to) {
        (None, Some(ZoneKind::Battlefield)) => format!("{what} enters the battlefield"),
        (Some(ZoneKind::Battlefield), Some(ZoneKind::Graveyard)) => format!("{what} dies"),
        (Some(ZoneKind::Battlefield), None) => format!("{what} leaves the battlefield"),
        (None, Some(ZoneKind::Graveyard)) => format!("{what} is put into a graveyard"),
        (Some(ZoneKind::Battlefield), Some(ZoneKind::Exile)) => {
            format!("{what} is exiled from the battlefield")
        }
        (Some(from), Some(to)) => format!(
            "{what} moves from {} to {}",
            phrase::zone_text(from),
            phrase::zone_text(to)
        ),
        (Some(from), None) => format!("{what} leaves {}", phrase::zone_text(from)),
        (None, Some(to)) => format!("{what} moves to {}", phrase::zone_text(to)),
        (None, None) => format!("{what} changes zones"),
    }
}

/// "they can't search libraries", "spells and abilities they control can't make them search their own library".
fn searches(ctx: &Ctx, rule: &GameRule) -> String {
    match rule {
        GameRule::OwnSpellsCantSearch(who) => format!(
            "spells and abilities {} control can't make them search their own library",
            phrase::who(ctx, who)
        ),
        GameRule::CantSearch(who) => format!("{} can't search libraries", phrase::who(ctx, who)),
        GameRule::SearchTop { who, count } => format!(
            "{} search only the top {count} cards of a library they would search",
            phrase::who(ctx, who)
        ),
        _ => String::new(),
    }
}

/// A rule of the game a static ability or an effect sets.
pub(super) fn rule(ctx: &Ctx, rule: &GameRule) -> String {
    let said = written::settle(rule_typed(ctx, rule), || written::rule(ctx, rule));
    written::settle(said, || match rule {
        GameRule::Cant { who, action } => {
            prohibited_else(ctx, action).map(|does| cant_do(ctx, who, &does))
        }
        _ => None,
    })
}

/// [`rule`] in the words of the sheet alone.
#[allow(clippy::too_many_lines)] // one arm for every rule
fn rule_typed(ctx: &Ctx, rule: &GameRule) -> String {
    match rule {
        GameRule::MustAttackAt { who, of, at } => {
            r5501_attack_at(ctx, who.as_ref(), of.as_ref(), at)
        }
        GameRule::Cant { who, action } => cant(ctx, rule, who, action),
        GameRule::MustAttack(who) => {
            format!("{} must attack each combat if able", phrase::who(ctx, who))
        }
        GameRule::MustBlock(who) => format!("{} must block if able", phrase::who(ctx, who)),
        GameRule::MustBlockAttacker { who, attacker } => format!(
            "{} block{} {} if able",
            phrase::who(ctx, who),
            if matches!(who, Ref::This | Ref::Target(_)) {
                "s"
            } else {
                ""
            },
            phrase::who(ctx, attacker)
        ),
        GameRule::Combat { who, quirk } => r400_combat_words(ctx, who, quirk),
        GameRule::CantBeCountered(who) => format!("{} can't be countered", phrase::who(ctx, who)),
        GameRule::DamageStaysOn(who) => format!(
            "damage that would be dealt to {} can't be prevented or dealt instead to another permanent or player",
            phrase::who(ctx, who)
        ),
        GameRule::DamageStaysFrom(who) => format!(
            "damage {} would deal to a creature can't be prevented or dealt instead to another permanent or player",
            phrase::who(ctx, who)
        ),
        GameRule::CantBeRegenerated(who) => {
            format!("{} can't be regenerated", phrase::who(ctx, who))
        }
        GameRule::CantGainLife(who) => format!("{} can't gain life", phrase::who(ctx, who)),
        GameRule::CantLoseLife(who) => format!("{} can't lose life", phrase::who(ctx, who)),
        GameRule::CostColorsDrawn(who) => format!(
            "the colors of the mana symbols in the costs of spells {} cast are drawn anew each round within the color identity of their commanders",
            phrase::who(ctx, who)
        ),
        GameRule::NoCommanderTax(who) => format!("{} pay no commander tax", phrase::who(ctx, who)),
        GameRule::CantDraw(who) => format!("{} can't draw cards", phrase::who(ctx, who)),
        GameRule::CantSearch(_) | GameRule::OwnSpellsCantSearch(_) | GameRule::SearchTop { .. } => {
            searches(ctx, rule)
        }
        GameRule::EchoRather(rather) => format!(
            "you may pay {} rather than the echo cost of permanents you control",
            cost(ctx, rather)
        ),
        GameRule::NoMaxHandSize(who) => {
            format!("{} has no maximum hand size", phrase::who(ctx, who))
        }
        GameRule::SkipDrawStep(who) => format!("{} skips the draw step", phrase::who(ctx, who)),
        GameRule::R6500CounterCap {
            what,
            counter,
            most,
        } => format!(
            "{} can't have more than {most} {} counters on it",
            phrase::who(ctx, what),
            counter.name()
        ),
        GameRule::R6500ZeroLoyaltyStays(who) => format!(
            "planeswalkers {} controls aren't put into their owners' graveyards for having 0 loyalty",
            phrase::who(ctx, who)
        ),
        GameRule::R122CascadeLand(who) => format!(
            "as {} cascades, they may put a land card from among the exiled cards onto the battlefield tapped",
            phrase::who(ctx, who)
        ),
        GameRule::R6007ExhaustAgain(who) => format!(
            "during their turn, as long as {} hasn't activated an exhaust ability this turn, they may activate exhaust abilities as though they haven't been activated",
            phrase::who(ctx, who)
        ),
        GameRule::MaxHandSize { who, size } => format!(
            "{} has a maximum hand size of {}",
            phrase::who(ctx, who),
            phrase::amount(ctx, size)
        ),
        GameRule::HandSizeChange { who, by } => format!(
            "{} has a maximum hand size changed by {}",
            phrase::who(ctx, who),
            phrase::amount(ctx, by)
        ),
        GameRule::NoLegendRule(who) => format!(
            "the legend rule does not apply to {}",
            phrase::who(ctx, who)
        ),
        GameRule::Ce6OthersGraveyardsAsOwn(who) => format!(
            "{} may play lands and cast spells from other players' graveyards as though they were in their own",
            phrase::who(ctx, who)
        ),
        GameRule::NoLegendRuleFor(what) => format!(
            "the legend rule does not apply to {}",
            phrase::selector(ctx, what)
        ),
        GameRule::UntapDuring { what, whose } => format!(
            "untap {} during the untap step of {}",
            phrase::selectors(ctx, what),
            phrase::who(ctx, whose)
        ),
        GameRule::Ce7DrawDuring(whose) => format!(
            "you draw a card during the draw step of {}",
            phrase::who(ctx, whose)
        ),
        GameRule::UntapLimit { who, what, count } => format!(
            "{} can't untap more than {count} of {} during their untap steps",
            phrase::who(ctx, who),
            phrase::selectors(ctx, what)
        ),
        GameRule::MayCast(permission) => {
            let from = permission.from.map_or_else(String::new, |zone| {
                format!(" from {}", phrase::zone_text(zone))
            });
            let free = if permission.free {
                " without paying its mana cost"
            } else {
                ""
            };
            format!(
                "{}{} may {} {}{}{from}{free}{}",
                if permission.once {
                    "once during each of your turns, "
                } else {
                    ""
                },
                phrase::who(ctx, &permission.who),
                if permission.play { "play" } else { "cast" },
                phrase::named_kind(ctx, &permission.what, "card", true),
                permission
                    .only
                    .as_ref()
                    .map_or_else(String::new, |only| format!(
                        " (only {})",
                        phrase::who(ctx, only)
                    )),
                permission_terms(ctx, permission)
            )
        }
        GameRule::ExileFound(who) => format!(
            "{} exile each card they find while they search their libraries, and you may play those cards while they remain exiled, spending mana as though it were mana of any color",
            phrase::who(ctx, who)
        ),
        GameRule::ControlSearches(who) => format!(
            "you control {} while they search their libraries",
            phrase::who(ctx, who)
        ),
        GameRule::AttackLimit(most) => {
            format!("no more than {most} creatures can attack each combat")
        }
        GameRule::BlockLimit(most) => {
            format!("no more than {most} creatures can block each combat")
        }
        other => more::rule(ctx, other).unwrap_or_else(|| generic::node(ctx, other)),
    }
}

/// What a cast permission asks besides the cards it names: its costs, the mana it lets pay, flash and when it is open.
fn permission_terms(ctx: &Ctx, permission: &CastPermission) -> String {
    let mut terms = String::new();
    if let Some(rather) = &permission.rather {
        let _ = write!(terms, " (instead of its mana cost: {})", cost(ctx, rather));
    }
    if let Some(additional) = &permission.additional {
        let _ = write!(
            terms,
            " (in addition to its other costs: {})",
            cost(ctx, additional)
        );
    }
    match permission.spend_as {
        SpendAs::Normal => {}
        SpendAs::AnyColor => terms += ", spending mana as though it were mana of any color",
        SpendAs::AnyType => terms += ", spending mana as though it were mana of any type",
        SpendAs::ColorlessAsAnyColor => {
            terms += ", spending colorless mana as though it were mana of any color";
        }
        SpendAs::SnowAsAnyColor => {
            terms += ", spending mana from snow sources as though it were mana of any color";
        }
    }
    if permission.flash {
        terms += " as though it had flash";
    }
    if let Some(when) = &permission.when {
        let _ = write!(terms, " while {}", phrase::condition(ctx, when));
    }
    terms
}

/// A keyword with its parameter: "flying", "ward {2}", "protection from red", "hexproof from monocolored".
pub(super) fn keyword(ctx: &Ctx, keyword: &Keyword) -> String {
    written::settle(keyword_typed(ctx, keyword), || {
        written::keyword(ctx, keyword)
    })
}

/// [`keyword`] in the words of the sheet alone.
fn keyword_typed(ctx: &Ctx, keyword: &Keyword) -> String {
    if let Keyword::HexproofFrom(quality) = keyword
        && let Some(word) = crate::compile::hexproof_word(quality)
    {
        return format!("hexproof from {word}");
    }
    if let Some(words) = more::keyword(ctx, keyword) {
        return words;
    }
    let Ok(serde_json::Value::Object(map)) = serde_json::to_value(keyword) else {
        return generic::node(ctx, keyword);
    };
    let Some((name, inner)) = map.iter().next().filter(|_| map.len() == 1) else {
        return generic::node(ctx, keyword);
    };
    let head = generic::words(name);
    if let Ok(objects) = serde_json::from_value::<Selector>(inner.clone()) {
        let shown = phrase::selector(ctx, &objects);
        let from = if name == "Protection" { " from" } else { "" };
        format!(
            "{head}{from} {}",
            shown.strip_suffix(" permanent").unwrap_or(&shown)
        )
    } else if let Ok(paid) = serde_json::from_value::<Cost>(inner.clone()) {
        format!("{head} {}", cost(ctx, &paid))
    } else {
        // A number or a name is said as it stands: "crew 2", "partner with Alphinaud Leveilleur".
        let shown = generic::text(ctx, inner);
        if shown.contains(written::RAW) {
            generic::node(ctx, keyword)
        } else {
            format!("{head} {shown}")
        }
    }
}

/// A signed number for a power or toughness change: `+2`, `-1`, `X`.
fn signed(ctx: &Ctx, amount: &Amount) -> String {
    match amount {
        Amount::Fixed(number) if *number >= 0 => format!("+{number}"),
        Amount::Fixed(number) => number.to_string(),
        other => phrase::amount(ctx, other),
    }
}

/// The changes a continuous effect or a static ability makes, one step each.
pub(super) fn modifications(ctx: &Ctx, mods: &[Modification], depth: u8, out: &mut Vec<Step>) {
    for change in mods {
        match change {
            Modification::GrantAbility(ability) => {
                out.push(Step::new(depth, "gains this ability:"));
                steps::ability_into(ability, depth + 1, out);
            }
            other => out.push(Step::new(depth, modification(ctx, other))),
        }
    }
}

/// One change as a line.
pub(super) fn modification(ctx: &Ctx, change: &Modification) -> String {
    written::settle(modification_typed(ctx, change), || {
        written::modification(ctx, change)
    })
}

/// [`modification`] in the words of the sheet alone.
fn modification_typed(ctx: &Ctx, change: &Modification) -> String {
    match change {
        Modification::ModifyPT { power, toughness } => {
            let plain = |amount: &Amount| matches!(amount, Amount::Fixed(_) | Amount::X);
            if plain(power) && plain(toughness) {
                format!("gets {}/{}", signed(ctx, power), signed(ctx, toughness))
            } else if power == toughness {
                format!("gets +N/+N, where N is {}", phrase::amount(ctx, power))
            } else {
                format!(
                    "gets +({})/+({})",
                    phrase::amount(ctx, power),
                    phrase::amount(ctx, toughness)
                )
            }
        }
        Modification::SetPT { power, toughness }
            if [power, toughness]
                .iter()
                .all(|amount| matches!(amount, Amount::Fixed(_) | Amount::X)) =>
        {
            format!(
                "has base power and toughness {}/{}",
                phrase::amount(ctx, power),
                phrase::amount(ctx, toughness)
            )
        }
        Modification::SetPT { power, toughness } => format!(
            "has base power {} and base toughness {}",
            phrase::amount(ctx, power),
            phrase::amount(ctx, toughness)
        ),
        Modification::AddKeyword(keyword_of) => format!("gains {}", keyword(ctx, keyword_of)),
        Modification::RemoveKeyword(keyword_of) => format!("loses {}", keyword(ctx, keyword_of)),
        Modification::AddType(kind) => {
            format!("is also a {}", generic::words(&format!("{kind:?}")))
        }
        Modification::AddSubtype(kind) => format!("is also a {}", kind.0),
        Modification::LoseAbilities => "loses all abilities".to_owned(),
        Modification::LoseAbilitiesExceptMana => {
            "loses all abilities except mana abilities".to_owned()
        }
        Modification::SetLoyalty(loyalty) => {
            format!("has starting loyalty {}", phrase::amount(ctx, loyalty))
        }
        Modification::CantAttack => "can't attack".to_owned(),
        Modification::CantBlock => "can't block".to_owned(),
        Modification::CantBeBlocked => "can't be blocked".to_owned(),
        Modification::CantBeBlockedBy(blockers) => {
            format!("can't be blocked by {}", phrase::selectors(ctx, blockers))
        }
        Modification::DoesntUntap => "doesn't untap during its controller's untap step".to_owned(),
        Modification::ChangeTextChosen { from, to } => {
            format!(
                "has every instance of the word chosen as {from} replaced by the word chosen as {to}"
            )
        }
        Modification::ChangeTextChosenTo { from, to } => {
            format!("has every instance of the word chosen as {from} replaced by {to}")
        }
        Modification::R612ExchangeTextBoxes => "exchange their text boxes".to_owned(),
        Modification::SetController(player) => {
            format!("is controlled by {}", phrase::who(ctx, player))
        }
        other => more::modification(ctx, other).unwrap_or_else(|| generic::node(ctx, other)),
    }
}

/// An assembly replaced (Steamflogger Boss); `None` for any other event.
fn p170b_replace_when(ctx: &Ctx, when: &ReplaceWhen) -> Option<String> {
    let ReplaceWhen::P170bAssembles { what } = when else {
        return None;
    };
    Some(format!(
        "{} would assemble a Contraption",
        phrase::selector(ctx, what)
    ))
}

/// What a replacement effect waits for.
#[allow(clippy::too_many_lines)] // one arm for every shape
pub(super) fn replace_when(ctx: &Ctx, when: &ReplaceWhen) -> String {
    if let Some(text) = r115_replace_when(ctx, when).or_else(|| p170b_replace_when(ctx, when)) {
        return text;
    }
    match when {
        ReplaceWhen::TokenCreation { controller, what } => format!(
            "{} would be created under {} control",
            phrase::selectors(ctx, what).replace("permanents", "tokens"),
            phrase::whose(ctx, controller)
        ),
        ReplaceWhen::CountersPut { on, counter, .. } => format!(
            "{} counters would be put on {}",
            counter
                .as_ref()
                .map_or_else(|| "any".to_owned(), phrase::counter_text),
            on.as_ref()
                .map_or_else(|| "a permanent".to_owned(), |on| phrase::who(ctx, on))
        ),
        ReplaceWhen::Damage { to, source, combat } => format!(
            "{} would deal {}damage{}",
            phrase::source(ctx, source),
            match combat {
                Some(true) => "combat ",
                Some(false) => "noncombat ",
                None => "",
            },
            to.as_ref()
                .map_or_else(String::new, |to| format!(" to {}", recipient(ctx, to)))
        ),
        ReplaceWhen::Enters { what } => format!(
            "{} would enter the battlefield",
            phrase::selector(ctx, what)
        ),
        ReplaceWhen::Destroyed { what } => {
            format!("{} would be destroyed", phrase::selector(ctx, what))
        }
        ReplaceWhen::Discarded {
            what,
            by: None,
            effect: false,
        } => {
            format!("{} would be discarded", phrase::selector(ctx, what))
        }
        ReplaceWhen::Discarded {
            what,
            by: None,
            effect: true,
        } => format!(
            "an effect causes {} to be discarded",
            phrase::selector(ctx, what)
        ),
        ReplaceWhen::Discarded {
            what, by: Some(by), ..
        } => format!(
            "a spell or ability {} control causes {} to be discarded",
            phrase::who(ctx, by),
            phrase::selector(ctx, what)
        ),
        ReplaceWhen::BecomesAttached { what } => {
            format!("{} would become attached", phrase::selector(ctx, what))
        }
        ReplaceWhen::R6603DrawsSeveral { who, at_least } => format!(
            "{} would draw {at_least} or more cards at once",
            phrase::who(ctx, who)
        ),
        ReplaceWhen::R6603Transforms { what } => {
            format!("{} transforms into this face", phrase::selector(ctx, what))
        }
        ReplaceWhen::Countered { what } => {
            format!("{} would be countered", phrase::selector(ctx, what))
        }
        ReplaceWhen::R6503Resolves { what } => format!(
            "{} would be put into a graveyard as it resolves",
            phrase::selector(ctx, what)
        ),
        ReplaceWhen::LifeGain {
            who,
            caused_own: false,
        } => format!("{} would gain life", phrase::who(ctx, who)),
        ReplaceWhen::LifeGain {
            who,
            caused_own: true,
        } => format!(
            "a spell or ability {} control would cause them to gain life",
            phrase::who(ctx, who)
        ),
        ReplaceWhen::LifeLoss { who } => format!("{} would lose life", phrase::who(ctx, who)),
        ReplaceWhen::R1193LifeReducedTo { who, at_most } => format!(
            "{} life total would be reduced to {at_most} or less",
            phrase::whose(ctx, who)
        ),
        ReplaceWhen::Mill { who } => {
            format!("{} would mill one or more cards", phrase::who(ctx, who))
        }
        ReplaceWhen::Draw { who, .. } => format!("{} would draw a card", phrase::who(ctx, who)),
        ReplaceWhen::Explores { what } => format!("{} would explore", phrase::selector(ctx, what)),
        ReplaceWhen::Connives { what } => format!("{} would connive", phrase::selector(ctx, what)),
        ReplaceWhen::Proliferates { who } => {
            format!("{} would proliferate", phrase::who(ctx, who))
        }
        ReplaceWhen::Scries { who } => format!("{} would scry", phrase::who(ctx, who)),
        ReplaceWhen::Surveils { who } => format!("{} would surveil", phrase::who(ctx, who)),
        ReplaceWhen::Learns { who } => format!("{} would learn", phrase::who(ctx, who)),
        ReplaceWhen::CopiesSpell { who } => {
            format!("{} would copy a spell", phrase::who(ctx, who))
        }
        ReplaceWhen::R6105Uncycled { what } => format!(
            "{} would be put into a graveyard from anywhere and it wasn't cycled",
            phrase::selector(ctx, what)
        ),
        other => more::replace_when(ctx, other).unwrap_or_else(|| generic::node(ctx, other)),
    }
}

/// What happens instead.
pub(super) fn replace_by(ctx: &Ctx, by: &ReplaceBy, depth: u8, out: &mut Vec<Step>) {
    match by {
        ReplaceBy::Prevent => out.push(Step::new(depth, "prevent it")),
        ReplaceBy::WithCounters {
            counter,
            count,
            tapped,
        } => out.push(Step::new(
            depth,
            format!(
                "it enters with {} {} counters{}",
                phrase::amount(ctx, count),
                phrase::counter_text(counter),
                if *tapped { ", tapped" } else { "" }
            ),
        )),
        ReplaceBy::Tapped => out.push(Step::new(depth, "it enters tapped")),
        ReplaceBy::Untapped => out.push(Step::new(depth, "it enters untapped")),
        ReplaceBy::Multiply(factor) => {
            out.push(Step::new(depth, format!("{factor} times as many")));
        }
        ReplaceBy::Add(extra) => out.push(Step::new(depth, format!("{extra} more are added"))),
        ReplaceBy::LossTimes(factor) => out.push(Step::new(
            depth,
            format!("they lose {factor} times that much life instead"),
        )),
        ReplaceBy::MoveTo(zone) => out.push(Step::new(
            depth,
            format!("it goes to {} instead", phrase::zone_text(*zone)),
        )),
        ReplaceBy::IntoLibrary { .. } => out.push(Step::new(depth, r6008_into_library(by))),
        ReplaceBy::BattlefieldUnderYours => out.push(Step::new(
            depth,
            "its card goes onto the battlefield under your control instead",
        )),
        ReplaceBy::InsteadNext(list) => {
            out.push(Step::new(depth, "the next time only, instead:"));
            effects::list(ctx, list, depth + 1, out);
        }
        ReplaceBy::Instead(list) => {
            out.push(Step::new(depth, "instead:"));
            effects::list(ctx, list, depth + 1, out);
        }
        ReplaceBy::ChooseAfter { first, choice } => choose_after(ctx, first, choice, depth, out),
        ReplaceBy::AsEntersWith {
            effects: list,
            counter,
            count,
        } => {
            out.push(Step::new(depth, "as it enters, first:"));
            effects::list(ctx, list, depth + 1, out);
            out.push(Step::new(
                depth,
                format!(
                    "then it enters with {} {} counters",
                    phrase::amount(ctx, count),
                    phrase::counter_text(counter)
                ),
            ));
        }
        ReplaceBy::AsEnters(list) => {
            out.push(Step::new(depth, "as it enters, first:"));
            effects::list(ctx, list, depth + 1, out);
        }
        ReplaceBy::Plus(list) => {
            out.push(Step::new(depth, "it happens, and with it:"));
            effects::list(ctx, list, depth + 1, out);
        }
        ReplaceBy::PreventAnd(list) | ReplaceBy::PreventedAnd(list) => {
            out.push(Step::new(depth, "prevent it, then:"));
            effects::list(ctx, list, depth + 1, out);
        }
        ReplaceBy::PreventNextAnd(list) => {
            out.push(Step::new(
                depth,
                "prevent the next such damage, then with the damage prevented:",
            ));
            effects::list(ctx, list, depth + 1, out);
        }
        ReplaceBy::PreventCountedAnd {
            most,
            effects: list,
        } => {
            out.push(Step::new(
                depth,
                format!(
                    "prevent up to {} of it in all, then with the damage prevented:",
                    phrase::amount(ctx, most)
                ),
            ));
            effects::list(ctx, list, depth + 1, out);
        }
        other => out.push(Step::new(
            depth,
            more::replace_by(ctx, other).unwrap_or_else(|| generic::node(ctx, other)),
        )),
    }
}

/// "you": a reference of a static ability's subject.
pub(super) fn affected(ctx: &Ctx, subject: &Ref) -> String {
    phrase::who(ctx, subject)
}

/// The words of a combat rule about the creatures `who`, the creatures a following attacker follows named.
fn r400_combat_words(ctx: &Ctx, who: &Ref, quirk: &CombatQuirk) -> String {
    if let CombatQuirk::AttackIfAnyAttacks(among) = quirk {
        return format!(
            "if {} attacks, {} attack if able",
            phrase::selector(ctx, among),
            phrase::who(ctx, who)
        );
    }
    combat_quirk(&phrase::who(ctx, who), quirk)
}

/// The words of a combat rule about the creatures `who`.
fn combat_quirk(who: &str, quirk: &CombatQuirk) -> String {
    match quirk {
        CombatQuirk::CantAttackAlone => format!("{who} can't attack alone"),
        CombatQuirk::CantBlockAlone => format!("{who} can't block alone"),
        CombatQuirk::AttackWithOthers { others, .. } => {
            format!("{who} can't attack unless at least {others} other chosen creatures attack")
        }
        CombatQuirk::BlockWithOthers { others, .. } => {
            format!("{who} can't block unless at least {others} other chosen creatures block")
        }
        CombatQuirk::AttackAlone => format!("{who} can attack only alone"),
        CombatQuirk::AttackWithAll => {
            format!("if {who} attack, all creatures their controller controls attack if able")
        }
        CombatQuirk::AttackIfAnyAttacks(_) => {
            format!("{who} attack if able once a chosen creature attacks")
        }
        CombatQuirk::AttackDespiteDefender => {
            format!("{who} can attack as though they didn't have defender")
        }
        CombatQuirk::AttackLastTurnAttackersDespiteDefender => format!(
            "{who} can attack players who attacked their controller during their last turn as though they didn't have defender"
        ),
        CombatQuirk::AttackAsThoughHaste => format!("{who} can attack as though they had haste"),
        CombatQuirk::BlockWhileTapped => format!("{who} can block as though they were untapped"),
        CombatQuirk::MayStayTapped => {
            format!("{who} may choose not to untap during their controller's untap step")
        }
        CombatQuirk::AssignsNoCombatDamage => format!("{who} assign no combat damage"),
        CombatQuirk::AssignsAsUnblocked => {
            format!("you may have {who} assign combat damage as though they weren't blocked")
        }
        CombatQuirk::AssignsAsThoughPositive => {
            format!("{who} assign combat damage as though their power were positive")
        }
        CombatQuirk::R6500StationsByToughness => {
            format!("{who} station permanents using their toughness rather than their power")
        }
        CombatQuirk::R122CrewStationTimes(times) => {
            format!("{who} station and crew as though their power were {times} times as great")
        }
        CombatQuirk::AssignsByToughness => {
            format!("{who} assign combat damage equal to their toughness rather than their power")
        }
        CombatQuirk::MustBeBlocked(Blocking::AtLeastOne) => {
            format!("{who} must be blocked if able")
        }
        CombatQuirk::MustBeBlocked(Blocking::Every) => {
            format!("all creatures able to block {who} do so")
        }
        CombatQuirk::MustBeBlockedBy(_) => {
            format!("the creatures it names that are able to block {who} do so")
        }
        CombatQuirk::MustBeBlockedByOne(_) => {
            format!("{who} must be blocked by a chosen kind of creature if able")
        }
        CombatQuirk::R6001MustBeBlockedByAtLeast(count) => {
            format!("{who} must be blocked by {count} or more creatures if able")
        }
        CombatQuirk::IgnoreLandwalk(_) | CombatQuirk::IgnoreAllLandwalk => {
            format!("{who} can be blocked as though they didn't have landwalk")
        }
        CombatQuirk::TapPower(TapPowerAs::Toughness) => {
            format!("{who} crew and saddle using their toughness rather than their power")
        }
        CombatQuirk::TapPower(TapPowerAs::Plus(more)) => {
            format!("{who} crew and saddle as though their power were {more} greater")
        }
        CombatQuirk::CrewPower(TapPowerAs::Toughness) => {
            format!("{who} crew using their toughness rather than their power")
        }
        CombatQuirk::CrewPower(TapPowerAs::Plus(more)) => {
            format!("{who} crew as though their power were {more} greater")
        }
        CombatQuirk::BlockIgnoringLandwalk => {
            format!("{who} can block creatures with landwalk as though they didn't have it")
        }
        CombatQuirk::BlockAsThoughShadow => {
            format!("{who} can block creatures with shadow as though they had shadow")
        }
        CombatQuirk::BlockIgnoringShadow => {
            format!("{who} can block creatures with shadow as though they didn't have shadow")
        }
        CombatQuirk::BlockAsThoughReach(_) => {
            format!("{who} can block some creatures with flying as though they had reach")
        }
        CombatQuirk::R109AssignsAmongDefenders => format!(
            "you may divide the combat damage of {who} among defending player and any creatures they control"
        ),
        CombatQuirk::R109UnblockedToCreature => format!(
            "if {who} are unblocked, you may have them assign their combat damage to a creature defending player controls"
        ),
        CombatQuirk::R109DefenderAssigns => format!(
            "the player {who} attack assigns their combat damage and divides it among their blockers"
        ),
        CombatQuirk::R109LethalFromOneSource => format!(
            "{who} are destroyed by lethal damage only when one source dealt lethal damage marked on them"
        ),
    }
}

/// The steps of effects as a permanent enters followed by the choice it keeps.
fn choose_after(
    ctx: &Ctx,
    first: &[crate::effect::Effect],
    choice: &crate::trigger::EntersChoice,
    depth: u8,
    out: &mut Vec<Step>,
) {
    out.push(Step::new(depth, "as it enters, first:"));
    effects::list(ctx, first, depth + 1, out);
    out.push(Step::new(
        depth,
        format!("then its controller chooses {}", generic::node(ctx, choice)),
    ));
}

/// "creatures that player controls must attack ~ each combat if able": a requirement to attack a planeswalker.
fn r5501_attack_at(ctx: &Ctx, who: Option<&Ref>, of: Option<&Ref>, at: &Ref) -> String {
    let attackers = match (who, of) {
        (Some(who), None) => phrase::who(ctx, who),
        (None, Some(of)) => format!("creatures {} controls", phrase::who(ctx, of)),
        (Some(who), Some(of)) => format!(
            "{} and creatures {} controls",
            phrase::who(ctx, who),
            phrase::who(ctx, of)
        ),
        (None, None) => "no creature".to_owned(),
    };
    format!(
        "{attackers} must attack {} each combat if able",
        phrase::who(ctx, at)
    )
}

/// The words of a move into its owner's library instead ("if its controller wants, it goes into its owner's library
/// instead, on top").
fn r6008_into_library(by: &ReplaceBy) -> String {
    let ReplaceBy::IntoLibrary {
        place,
        reveal,
        optional,
    } = by
    else {
        return String::new();
    };
    format!(
        "{}{}it goes into its owner's library instead, {}",
        if *optional {
            "if its controller wants, "
        } else {
            ""
        },
        if *reveal { "it is revealed and " } else { "" },
        match place {
            crate::effect::Place::Top => "on top".to_owned(),
            crate::effect::Place::Bottom => "on the bottom".to_owned(),
            crate::effect::Place::Below(n) => format!("below the top {n}"),
            crate::effect::Place::Shuffled => "shuffled in".to_owned(),
        }
    )
}

/// The events of the r115 replacements: a step beginning, an untap in the untap step, a countering by a player's spell
/// or ability and life paid while the library holds enough cards.
fn r115_replace_when(ctx: &Ctx, when: &ReplaceWhen) -> Option<String> {
    Some(match when {
        ReplaceWhen::R115UntapStep { what } => format!(
            "{} would untap during your untap step",
            phrase::selector(ctx, what)
        ),
        ReplaceWhen::R115BeginStep { step, whose } => format!(
            "{} would begin {}",
            phrase::who(ctx, whose),
            step_text(ctx, *step, whose)
        ),
        ReplaceWhen::R115CounteredBy { what, by } => format!(
            "a spell or ability {} control would counter {}",
            phrase::who(ctx, by),
            phrase::selector(ctx, what)
        ),
        ReplaceWhen::R115LifePay { who } => format!(
            "{} would pay life while {} library has at least that many cards in it",
            phrase::who(ctx, who),
            if matches!(who, Ref::You) {
                "your"
            } else {
                "their"
            }
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: triggers, costs, rules and changes read as English, and a part with no arm of its own still shows its variant.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::enters(
        r#"{"ZoneChange":{"what":[{"Type":"Creature"}],"to":"Battlefield"}}"#,
        "creature enters the battlefield"
    )]
    #[case::dies(
        r#"{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}}"#,
        "this permanent dies"
    )]
    #[case::cast(
        r#"{"SpellCast":{"what":[{"Type":"Enchantment"},"Spell"],"by":"You"}}"#,
        "you cast enchantment spell"
    )]
    #[case::upkeep(
        r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#,
        "the beginning of your upkeep"
    )]
    #[case::beginning_of_combat(
        r#"{"StepBegins":{"step":"BeginCombat","whose":"You"}}"#,
        "the beginning of combat on your turn"
    )]
    #[case::you_gain(r#"{"LifeGained":{"who":"You"}}"#, "you gain life")]
    #[case::they_draw(
        r#"{"Drew":{"who":"Opponents","what":[]}}"#,
        "each opponent draws a card"
    )]
    #[case::chapter(r#"{"Chapter":{"number":2}}"#, "chapter 2")]
    #[case::unworded(r#"{"Explored":{"what":["This"]}}"#, "this permanent explores")]
    fn triggers_read_as_events(#[case] json: &str, #[case] shown: &str) {
        let when: TriggerPattern = serde_json::from_str(json).unwrap();
        assert_eq!(trigger(&Ctx::none(), &when), shown);
    }

    #[rstest]
    #[case::mana(r#""{2}{R}""#, "{2}{R}")]
    #[case::tap(r#"["Tap"]"#, "{T}")]
    #[case::tap_and_sacrifice(r#"["Tap","SacrificeSelf"]"#, "{T}, sacrifice this permanent")]
    #[case::life(r#"[{"PayLife":2}]"#, "pay 2 life")]
    #[case::discard(r#"[{"Discard":{"count":1}}]"#, "discard a card")]
    #[case::spend_one(
        r#"[{"SpendCounters":{"counter":{"Other":"ectoplasm"}}}]"#,
        "spend 1 ectoplasm"
    )]
    #[case::spend_three(
        r#"[{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":3}}]"#,
        "spend 3 ectoplasm"
    )]
    #[case::x_of_a_graveyard(
        r#"[{"R121XIsPerOpponent":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]}]}]"#,
        "X is the number of artifact or creature cards in the graveyard of an opponent you choose"
    )]
    #[case::x_of_a_hand(
        r#"[{"R121XIsPerOpponent":[{"In":"Hand"}]}]"#,
        "X is the number of cards in the hand of an opponent you choose"
    )]
    #[case::craft(
        r#"[{"Craft":{"filter":[{"Type":"Artifact"},"Other"]}}]"#,
        "exile an other artifact card from the battlefield or your graveyard"
    )]
    fn costs_read_part_by_part(#[case] json: &str, #[case] shown: &str) {
        let parsed: Cost = serde_json::from_str(json).unwrap();
        assert_eq!(cost(&Ctx::none(), &parsed), shown);
    }

    #[rstest]
    #[case::bare(r#""Flying""#, "flying")]
    #[case::protection(r#"{"Protection":[{"Color":"Red"}]}"#, "protection from red")]
    #[case::ward(r#"{"Ward":"{2}"}"#, "ward {2}")]
    #[case::number(r#"{"Annihilator":2}"#, "annihilator 2")]
    fn keywords_read_with_their_parameters(#[case] json: &str, #[case] shown: &str) {
        let parsed: Keyword = serde_json::from_str(json).unwrap();
        assert_eq!(
            keyword(&Ctx::none(), &parsed).replace(written::RAW, ""),
            shown
        );
    }

    #[rstest]
    #[case::counters(
        r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"WithCounters":{"counter":"+1/+1","count":"X"}}}}"#,
        "it enters with X +1/+1 counters"
    )]
    #[case::prevent(
        r#"{"Replacement":{"when":{"Destroyed":{"what":["This"]}},"by":"Prevent"}}"#,
        "prevent it"
    )]
    #[case::the_next_time(
        r#"{"Replacement":{"when":{"Draw":{"who":"You"}},"by":{"InsteadNext":[{"GainLife":{"amount":5}}]}}}"#,
        "gain 5 life"
    )]
    fn replacements_say_what_happens_instead(#[case] json: &str, #[case] shown: &str) {
        let ability: crate::ability::Ability = serde_json::from_str(json).unwrap();
        let steps = steps::ability(&ability);
        assert_eq!(steps.last().map(|step| step.text.as_str()), Some(shown));
    }

    #[test]
    fn a_free_cost_is_not_blank() {
        assert_eq!(cost(&Ctx::none(), &Cost::default()), "no cost");
    }
}
