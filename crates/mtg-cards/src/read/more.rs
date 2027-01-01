//! Words for the shapes of the rules that are used on few cards: what the card writer words only as part of a longer
//! sentence, or not at all.

use std::fmt::Write as _;

use super::phrase::{self, Ctx};
use super::{Step, effects, generic, parts, steps};
use crate::ability::Ability;
use crate::cost::CostItem;
use crate::effect::{Effect, NewTargets, ValueKind};
use crate::keyword::Keyword;
use crate::modify::{GameRule, Modification, SpellBenefit};
use crate::refs::{Pred, Ref, Selector};
use crate::trigger::{ReplaceBy, ReplaceWhen, TriggerPattern};
use crate::value::{Amount, CastWay, Condition, TallyEvent, TurnTally};

/// The things the turn's log counts for an event, with what was done to or by them: "creatures that died".
fn logged(ctx: &Ctx, event: TallyEvent, who: &Ref, filter: &Selector) -> String {
    let things = phrase::selectors(ctx, filter);
    let by = match who {
        Ref::EachPlayer => "any player".to_owned(),
        Ref::Opponents => "your opponents".to_owned(),
        who => phrase::who(ctx, who),
    };
    let did = match event {
        TallyEvent::SpellCast => {
            return format!(
                "{} cast by {by}",
                phrase::named_kind(ctx, filter, "spell", true)
            );
        }
        TallyEvent::Died => "that died under the control of",
        TallyEvent::Entered => "that entered the battlefield under the control of",
        TallyEvent::TokenCreated => "created as tokens by",
        TallyEvent::Sacrificed => "sacrificed by",
        TallyEvent::Discarded => "discarded by",
        TallyEvent::Attacked => "that attacked, controlled by",
        TallyEvent::Blocked => "that blocked, controlled by",
        TallyEvent::Activated => "with an ability activated by",
        TallyEvent::TurnedFaceUp => "turned face up by",
        TallyEvent::Destroyed => "destroyed by",
        TallyEvent::Countered => "countered by",
        other => {
            let event = generic::node(ctx, &other);
            return format!("{things} with the event {event} for {by}");
        }
    };
    format!("{things} {did} {by}")
}

/// What a count of the turn is called ("the damage dealt to your opponents this turn"), of you, your opponents or
/// everybody; none for the counts few cards read.
fn tallied(who: &Ref, what: TurnTally) -> Option<String> {
    let (seat, have) = match who {
        Ref::You => ("you", "you've"),
        Ref::Opponents => ("your opponents", "your opponents have"),
        Ref::EachPlayer => ("players", "players have"),
        _ => return None,
    };
    let said = match what {
        TurnTally::DamageTaken | TurnTally::DamageTakenTotal => {
            format!("the damage dealt to {seat}")
        }
        TurnTally::CombatDamageTaken => format!("the combat damage dealt to {seat}"),
        TurnTally::NoncombatDamageTaken => format!("the noncombat damage dealt to {seat}"),
        TurnTally::Attackers => format!("the number of creatures {have} attacked with"),
        TurnTally::LifeGained => format!("the number of times {have} gained life"),
        TurnTally::LifeGainedTotal => format!("the life {have} gained"),
        TurnTally::LifeLost | TurnTally::LifeLostMost => format!("the life {have} lost"),
        TurnTally::SpellsCast => format!("the number of spells {have} cast"),
        TurnTally::InstantsAndSorceriesCast => {
            format!("the number of instant and sorcery spells {have} cast")
        }
        TurnTally::NoncreatureSpellsCast => {
            format!("the number of noncreature spells {have} cast")
        }
        TurnTally::CreatureSpellsCast => format!("the number of creature spells {have} cast"),
        TurnTally::Discarded => format!("the number of cards {have} discarded"),
        TurnTally::Drawn => format!("the number of cards {have} drawn"),
        TurnTally::LandsPlayed => format!("the number of lands {have} played"),
        TurnTally::Sacrificed => format!("the number of permanents {have} sacrificed"),
        _ => return None,
    };
    Some(format!("{said} this turn"))
}

/// An amount.
pub(super) fn amount(ctx: &Ctx, value: &Amount) -> Option<String> {
    let of = |amount: &Amount| phrase::amount(ctx, amount);
    Some(match value {
        Amount::When {
            condition,
            then,
            otherwise,
        } => format!(
            "({} if {}, otherwise {})",
            of(then),
            phrase::condition(ctx, condition),
            of(otherwise)
        ),
        Amount::Tally { event, who, filter } => format!(
            "the number of {} this turn",
            logged(ctx, *event, who, filter)
        ),
        Amount::TallyTotal {
            event,
            who,
            filter,
            stat,
        } => format!(
            "the total {} of the {} this turn",
            generic::words(&format!("{stat:?}")),
            logged(ctx, *event, who, filter)
        ),
        Amount::Tallied { who, what } => tallied(who, *what).unwrap_or_else(|| {
            format!(
                "the number for {} this turn of: {}",
                phrase::who(ctx, who),
                generic::words(&format!("{what:?}"))
            )
        }),
        Amount::Largest { who, of } => format!(
            "the most {} one of {} has",
            phrase::selectors(ctx, of),
            phrase::who(ctx, who)
        ),
        Amount::Smallest { who, of } => format!(
            "the fewest {} one of {} has",
            phrase::selectors(ctx, of),
            phrase::who(ctx, who)
        ),
        Amount::Remembered { on, slot, per } => {
            let per = per
                .as_ref()
                .map_or_else(String::new, |per| format!(" for {}", phrase::who(ctx, per)));
            format!(
                "the number {} remembers as “{slot}”{per}",
                phrase::who(ctx, on)
            )
        }
        Amount::ManaSpent { of, from } => {
            let kind = of.map_or_else(String::new, |of| format!("{{{}}} ", of.symbol()));
            let from = from.as_ref().map_or_else(String::new, |from| {
                format!(" from {} sources", generic::node(ctx, from))
            });
            format!("the amount of {kind}mana{from} spent to cast it")
        }
        Amount::CountedAsCast(inner) => format!("{}, counted as it was cast", of(inner)),
        Amount::Quotient {
            of: divided,
            by,
            up,
        } => format!(
            "{} divided by {}, rounded {}",
            of(divided),
            of(by),
            if *up { "up" } else { "down" }
        ),
        Amount::Difference(one, other) => {
            format!("the difference between {} and {}", of(one), of(other))
        }
        Amount::Bound(name) => match name.strip_suffix("~moved") {
            Some(name) => format!("the number of “{name}” that moved"),
            None => format!("“{name}”"),
        },
        Amount::ChosenAs(name) => format!("“{name}”"),
        Amount::HighestLife(who) => {
            format!("the highest life total among {}", phrase::who(ctx, who))
        }
        Amount::Ce6Doubling(inner) => format!("{} once more", of(inner)),
        Amount::DieResult(result) => match result {
            crate::value::DieResult::Only => "the result".to_owned(),
            crate::value::DieResult::Chosen => "the chosen result".to_owned(),
            crate::value::DieResult::Other => "the other result".to_owned(),
            crate::value::DieResult::Odd => "the number of odd results".to_owned(),
            crate::value::DieResult::Even => "the number of even results".to_owned(),
            crate::value::DieResult::Total => "the total of the results".to_owned(),
            crate::value::DieResult::Times(side) => format!("the number of results of {side}"),
            crate::value::DieResult::Distinct => "the number of different results".to_owned(),
        },
        _ => return None,
    })
}

/// How a spell was cast, after "it was cast".
fn way(way: CastWay) -> String {
    format!("it was cast with {}", generic::words(&format!("{way:?}")))
}

/// A condition as the words after "if".
pub(super) fn condition(ctx: &Ctx, condition: &Condition) -> Option<String> {
    Some(match condition {
        Condition::Not(inner) => format!("it is not so that {}", phrase::condition(ctx, inner)),
        Condition::ChosenWord { name, word } => format!("“{name}” is {word}"),
        Condition::Searched { who, zone } => format!(
            "{} searched {} this way",
            phrase::who(ctx, who),
            phrase::zone_text(*zone)
        ),
        Condition::Level { of, op, level } => format!(
            "the level of {} {}",
            phrase::who(ctx, of),
            phrase::comparison(*op, &level.to_string())
        ),
        Condition::Step(step) => {
            format!("it is the {}", parts::step_name(*step))
        }
        Condition::CastWith(with) => way(*with),
        Condition::ManaSpent(kind) => {
            format!("{{{}}} was spent to cast it", kind.symbol())
        }
        Condition::Matches { subject, selector } => format!(
            "{} is {}",
            phrase::who(ctx, subject),
            phrase::a_selector(ctx, selector)
        ),
        _ => return None,
    })
}

/// The event of a trigger.
pub(super) fn trigger(ctx: &Ctx, when: &TriggerPattern) -> Option<String> {
    let of = |what: &Selector| phrase::a_selector(ctx, what);
    let by = |who: &Ref| match who {
        Ref::EachPlayer => "a player".to_owned(),
        Ref::Opponents => "an opponent".to_owned(),
        who => phrase::who(ctx, who),
    };
    Some(match when {
        TriggerPattern::BecomesTarget { what, by } => {
            format!("{} becomes the target of {}", of(what), of(by))
        }
        TriggerPattern::Ce6Crews { what, saddle } => {
            let what = of(what);
            if *saddle {
                format!("{what} saddles a Mount")
            } else {
                format!("{what} crews a Vehicle")
            }
        }
        TriggerPattern::AttacksPlayer { what, at } => format!("{} attacks {}", of(what), by(at)),
        TriggerPattern::AttacksPlayerOrPlaneswalker { what, at } => format!(
            "{} attacks {} or a planeswalker they control",
            of(what),
            by(at)
        ),
        TriggerPattern::Discarded { what, by: who } => {
            format!("{} is discarded by {}", phrase::a_card(ctx, what), by(who))
        }
        TriggerPattern::Sacrificed { what, by: who } => {
            format!("{} is sacrificed by {}", of(what), by(who))
        }
        TriggerPattern::Cycled { what, by: who } => {
            format!("{} is cycled by {}", phrase::a_card(ctx, what), by(who))
        }
        TriggerPattern::TurnedFaceUp { what } => format!("{} is turned face up", of(what)),
        TriggerPattern::Unblocked { what } => format!("{} attacks and isn't blocked", of(what)),
        TriggerPattern::Did { action, who, what } => {
            let action = generic::node(ctx, action);
            let what = if what.0.is_empty() {
                String::new()
            } else {
                format!(" ({})", phrase::selector(ctx, what))
            };
            format!("the action {action} is done by {}{what}", by(who))
        }
        _ => return None,
    })
}

/// An event a replacement waits for.
pub(super) fn replace_when(ctx: &Ctx, when: &ReplaceWhen) -> Option<String> {
    let ReplaceWhen::ZoneChange { what, from, to } = when else {
        return None;
    };
    let from = from.map_or_else(String::new, |zone| {
        format!(" from {}", phrase::zone_text(zone))
    });
    let to = to.map_or_else(
        || " to any zone".to_owned(),
        |zone| format!(" to {}", phrase::zone_text(zone)),
    );
    Some(format!(
        "{} would go{from}{to}",
        phrase::a_selector(ctx, what)
    ))
}

/// What a replacement does instead.
pub(super) fn replace_by(ctx: &Ctx, by: &ReplaceBy) -> Option<String> {
    Some(match by {
        ReplaceBy::Redirect {
            to,
            next: false,
            optional,
        } => format!(
            "{}it is dealt to {} instead",
            if *optional { "you may have it: " } else { "" },
            phrase::who(ctx, to)
        ),
        ReplaceBy::RedirectUpTo { most, to } => format!(
            "up to {most} of it is dealt to {} instead",
            phrase::who(ctx, to)
        ),
        ReplaceBy::R121PreventCountedNext(most) => {
            format!("prevent the next {} of it", phrase::amount(ctx, most))
        }
        ReplaceBy::PreventAmount(most) => {
            format!("prevent {} of it", phrase::amount(ctx, most))
        }
        ReplaceBy::R615PreventOfEachSource(most) => format!(
            "prevent {} of all the damage one source deals at once",
            phrase::amount(ctx, most)
        ),
        _ => return None,
    })
}

/// "Rebound", "Devour artifact 2": a keyword and its number.
pub(super) fn keyword(ctx: &Ctx, keyword: &Keyword) -> Option<String> {
    let cost = |paid| parts::cost(ctx, paid);
    let counted = |name: &str, count: u32| {
        if count == 0 {
            name.to_owned()
        } else {
            format!("{name} {count}")
        }
    };
    Some(match keyword {
        Keyword::ProtectionSparing { from, spares } => {
            let from = phrase::selector(ctx, from);
            let from = from.strip_prefix("permanent ").unwrap_or(&from);
            format!(
                "protection from {}, which doesn't remove {}",
                from.strip_suffix(" permanent").unwrap_or(from),
                phrase::selector(ctx, spares)
            )
        }
        Keyword::Macro { name, amount } => counted(&generic::words(name), *amount),
        Keyword::MacroX { name, x } => format!(
            "{} X, where X is {}",
            generic::words(name),
            phrase::amount(ctx, x)
        ),
        Keyword::Suspend { time, cost: paid } => {
            format!("{}—{}", counted("suspend", *time), cost(paid))
        }
        Keyword::Typecycling { find, cost: paid } => {
            format!("{}cycling {}", phrase::selector(ctx, find), cost(paid))
        }
        Keyword::EquipTo { to, cost: paid } => {
            format!("equip {} {}", phrase::selector(ctx, to), cost(paid))
        }
        Keyword::Devour { counters, of } => {
            let of = if of.0 == [Pred::Type(mtg_core::card::CardType::Creature)] {
                String::new()
            } else {
                format!("{} ", phrase::selector(ctx, of))
            };
            format!("devour {of}{counters}")
        }
        Keyword::Awaken { count, cost: paid } => format!("awaken {count}—{}", cost(paid)),
        Keyword::Splice { onto, cost: paid } => {
            format!("splice onto {} {}", generic::node(ctx, onto), cost(paid))
        }
        Keyword::Prototype {
            cost: paid,
            power,
            toughness,
        } => format!("prototype {}, {power}/{toughness}", cost(paid)),
        Keyword::Cleave { cost: paid, spell } => {
            format!("cleave {}, which does {}", cost(paid), in_a_line(spell))
        }
        Keyword::Craft(paid) => format!("craft {}", cost(paid)),
        Keyword::Miracle(paid) => format!("miracle {}", cost(paid)),
        Keyword::Backup { count, abilities } => {
            let given: Vec<String> = abilities.iter().map(in_a_line).collect();
            format!("backup {count} giving {}", given.join(" and "))
        }
        _ => return None,
    })
}

/// The steps of an ability in one line, for one that stands inside another's step.
pub(super) fn in_a_line(ability: &Ability) -> String {
    let mut inner = Vec::new();
    steps::ability_into(ability, 0, &mut inner);
    let steps: Vec<String> = inner.into_iter().map(|step| step.text).collect();
    format!("“{}”", steps.join("; "))
}

/// A part of a cost.
pub(super) fn cost(ctx: &Ctx, item: &CostItem) -> Option<String> {
    let cards = |count: &Amount, filter: &Selector| {
        if *count == Amount::one() {
            phrase::a_card(ctx, filter)
        } else {
            format!(
                "{} {}",
                phrase::amount(ctx, count),
                phrase::named_kind(ctx, filter, "card", true)
            )
        }
    };
    Some(match item {
        CostItem::R121XIsPerOpponent(filter) => {
            let hand = Pred::In(crate::refs::ZoneKind::Hand);
            let zone = if filter.0.contains(&hand) {
                "hand"
            } else {
                "graveyard"
            };
            let kinds = filter.0.iter().filter(|pred| **pred != hand);
            let kinds = Selector(kinds.cloned().collect());
            format!(
                "X is the number of {} in the {zone} of an opponent you choose",
                phrase::named_kind(ctx, &kinds, "card", true)
            )
        }
        CostItem::RevealFromHand { filter, count } => {
            format!("reveal {} from your hand", cards(count, filter))
        }
        CostItem::ExileFromHand { filter, count } => {
            format!("exile {} from your hand", cards(count, filter))
        }
        CostItem::Changed {
            change,
            mana,
            per,
            condition,
        } => {
            let more = if *change == crate::ability::CostChange::Increase {
                "more"
            } else {
                "less"
            };
            let mut text = format!("which costs {mana} {more}");
            if *per != Amount::one() {
                let _ = write!(text, " times {}", phrase::amount(ctx, per));
            }
            if let Some(held) = condition {
                let _ = write!(text, " if {}", phrase::condition(ctx, held));
            }
            text
        }
        _ => return None,
    })
}

/// What the next spell gets, after "the next spell you cast".
fn benefit_words(ctx: &Ctx, benefit: &SpellBenefit) -> String {
    match benefit {
        SpellBenefit::Cost { change, mana, per } => {
            let more = if *change == crate::ability::CostChange::Increase {
                "more"
            } else {
                "less"
            };
            let times = if *per == Amount::one() {
                String::new()
            } else {
                format!(", times {}", phrase::amount(ctx, per))
            };
            format!("costs {mana} {more}{times}")
        }
        SpellBenefit::Flash => "can be cast as though it had flash".to_owned(),
        SpellBenefit::Free => "can be cast without paying its mana cost".to_owned(),
        SpellBenefit::Keyword(keyword) => format!("has {}", parts::keyword(ctx, keyword)),
        SpellBenefit::Uncounterable => "can't be countered".to_owned(),
        SpellBenefit::Rather(cost) => format!(
            "can be cast for {} rather than its mana cost",
            parts::cost(ctx, cost)
        ),
        SpellBenefit::R6503Resolves(by) => format!(
            "as it resolves, in place of its move to the graveyard: {}",
            replace_by(ctx, by).unwrap_or_else(|| generic::node(ctx, by))
        ),
        SpellBenefit::R112SpendAs(spend) => {
            format!("can be paid for as follows: {}", generic::node(ctx, spend))
        }
    }
}

/// A rule of the game.
pub(super) fn rule(ctx: &Ctx, rule: &GameRule) -> Option<String> {
    Some(match rule {
        GameRule::PlayersHave { who, keyword } => format!(
            "{} have {}",
            phrase::who(ctx, who),
            parts::keyword(ctx, keyword)
        ),
        GameRule::NextSpell { who, what, benefit } => format!(
            "the next {} {} casts {}",
            phrase::named_kind(ctx, what, "spell", false),
            phrase::who(ctx, who),
            benefit_words(ctx, benefit)
        ),
        GameRule::SpellCost {
            applies_to,
            change,
            mana,
            per,
        } => {
            let more = if *change == crate::ability::CostChange::Increase {
                "more"
            } else {
                "less"
            };
            let times = if *per == Amount::one() {
                String::new()
            } else {
                format!(", times {}", phrase::amount(ctx, per))
            };
            format!(
                "{} cost {mana} {more} to cast{times}",
                phrase::named_kind(ctx, applies_to, "spell", true)
            )
        }
        GameRule::LifeFloor { who, floor } => format!(
            "damage that would reduce the life total of {} to less than {floor} reduces it to {floor} instead",
            phrase::who(ctx, who)
        ),
        GameRule::MustAttackPlayers { who, players } => format!(
            "{} must attack {} if able",
            phrase::who(ctx, who),
            phrase::who(ctx, players)
        ),
        GameRule::MayCastRather { only, cost } => format!(
            "the owner of {} may cast it for {cost} rather than its mana cost",
            phrase::who(ctx, only)
        ),
        GameRule::TriggerAgain { cause, source } => {
            let source = source.as_ref().map_or_else(
                || "an ability of a permanent you control".to_owned(),
                |source| format!("an ability of {}", phrase::a_selector(ctx, source)),
            );
            let cause = cause.as_ref().map_or_else(String::new, |cause| {
                format!(" as {}", parts::trigger(ctx, cause))
            });
            format!("when {source} triggers{cause}, it triggers one more time")
        }
        _ => return None,
    })
}

/// A change of an object.
pub(super) fn modification(ctx: &Ctx, change: &Modification) -> Option<String> {
    let list = |words: Vec<String>| words.join(" and ");
    let subtypes = |kinds: &[mtg_core::card::Subtype]| {
        list(kinds.iter().map(|kind| kind.0.clone()).collect::<Vec<_>>())
    };
    Some(match change {
        Modification::GrantAbility(ability) => format!("has {}", in_a_line(ability)),
        Modification::GainAbilitiesOf(of) => {
            format!("has the abilities of {}", phrase::who(ctx, of))
        }
        Modification::RemoveSupertype(kind) => {
            format!("isn't {}", generic::words(&format!("{kind:?}")))
        }
        Modification::SetCreatureTypes(kinds) => {
            format!("is {} and no other creature type", subtypes(kinds))
        }
        Modification::SetLandTypes(kinds) => {
            format!("is {} and no other land type", subtypes(kinds))
        }
        Modification::SetLandTypesChosen(name) => {
            format!("is of the basic land type “{name}” and no other land type")
        }
        Modification::SetColors(colors) if colors.is_empty() => "is colorless".to_owned(),
        Modification::SetColors(colors) => format!(
            "is {} and no other color",
            list(
                colors
                    .iter()
                    .map(|color| generic::words(&format!("{color:?}")))
                    .collect()
            )
        ),
        _ => return None,
    })
}

/// A quality of an object, as the words after its noun.
pub(super) fn quality(ctx: &Ctx, pred: &Pred) -> Option<String> {
    let of = |amount: &Amount| phrase::amount(ctx, amount);
    Some(match pred {
        Pred::WasCast { by, from } => {
            let by = by
                .as_ref()
                .map_or_else(String::new, |by| format!(" by {}", phrase::who(ctx, by)));
            let from = from.map_or_else(String::new, |zone| {
                format!(" from {}", phrase::zone_text(zone))
            });
            format!("that was cast{by}{from}")
        }
        Pred::Clread21NewToController => {
            "that came under its controller's control this turn".to_owned()
        }
        Pred::R114TargetsOnlyOne(what) => {
            format!("that targets only {}", phrase::a_selector(ctx, what))
        }
        Pred::SharesSubtype(of) => {
            format!("that shares a creature type with {}", phrase::who(ctx, of))
        }
        Pred::SharesColor(of) => format!("that shares a color with {}", phrase::who(ctx, of)),
        Pred::ExiledWith(of) => format!("exiled with {}", phrase::who(ctx, of)),
        Pred::AttachedTo(to) => format!("attached to {}", phrase::who(ctx, to)),
        Pred::Test { left, op, right } => format!(
            "for which {} {}",
            of(left),
            phrase::comparison(*op, &of(right))
        ),
        Pred::GreatestAmong { stat, group } => format!(
            "with the greatest {} among {}",
            generic::words(&format!("{stat:?}")),
            phrase::selectors(ctx, group)
        ),
        Pred::DidThisTurn {
            event,
            by,
            to,
            combat,
        } => {
            let mut text = format!("with the event {} this turn", generic::node(ctx, event));
            if *combat {
                text += " in combat";
            }
            if let Some(by) = by {
                let _ = write!(text, " by {}", phrase::who(ctx, by));
            }
            if let Some(to) = to {
                let _ = write!(text, " to {}", phrase::who(ctx, to));
            }
            text
        }
        _ => return None,
    })
}

/// What is chosen as a value: "a color".
fn value_kind(ctx: &Ctx, kind: &ValueKind) -> String {
    match kind {
        ValueKind::Color => "a color".to_owned(),
        ValueKind::Colors => "any number of colors".to_owned(),
        ValueKind::CreatureType => "a creature type".to_owned(),
        ValueKind::CardType => "a card type".to_owned(),
        ValueKind::LandType => "a land type".to_owned(),
        ValueKind::BasicLandType => "a basic land type".to_owned(),
        ValueKind::NonbasicLandType => "a nonbasic land type".to_owned(),
        ValueKind::R114PlaneswalkerType => "a planeswalker type".to_owned(),
        ValueKind::CardName(of) if of.0.is_empty() => "a card name".to_owned(),
        ValueKind::CardName(of) => format!("the name of {}", phrase::a_card(ctx, of)),
        ValueKind::Options(options) => options.join(" or "),
        ValueKind::ColorOrBasicLandType => "a color or a basic land type".to_owned(),
        ValueKind::Letter => "a letter".to_owned(),
        other => generic::node(ctx, other),
    }
}

/// How a spell's targets are changed.
fn new_targets(ctx: &Ctx, what: &Ref, to: NewTargets, onto: Option<&Ref>) -> String {
    let what = phrase::who(ctx, what);
    match to {
        NewTargets::Another => match onto {
            Some(onto) => format!("change the target of {what} to {}", phrase::who(ctx, onto)),
            None => format!("change the target of {what}"),
        },
        NewTargets::Choose => format!("you may choose new targets for {what}"),
        NewTargets::One => format!(
            "change one target of {what} to {}",
            onto.map_or_else(|| "another".to_owned(), |onto| phrase::who(ctx, onto))
        ),
        NewTargets::AnotherPlayer => format!("change the target of {what} to another player"),
        NewTargets::Clread22AnotherCreature => {
            format!("change the target of {what} to another creature")
        }
        NewTargets::Random => format!("change the target of {what} at random"),
        NewTargets::R113RandomNotYours => format!(
            "change the target of {what} at random to one that is not you or a permanent you control"
        ),
    }
}

/// Adds a list of effects under a line of its own; nothing for an empty list.
fn under(ctx: &Ctx, head: String, list: &[Effect], depth: u8, out: &mut Vec<Step>) {
    if !list.is_empty() {
        out.push(Step::new(depth, head));
        effects::list(ctx, list, depth + 1, out);
    }
}

/// An effect with others inside it; `false` for one worded elsewhere.
#[allow(clippy::too_many_lines)] // one arm for every shape
pub(super) fn block(ctx: &Ctx, effect: &Effect, depth: u8, out: &mut Vec<Step>) -> bool {
    match effect {
        Effect::Reflexive {
            targets,
            effects: list,
            condition,
        } => {
            let inner = ctx.with_targets(targets);
            let only = condition.as_ref().map_or_else(String::new, |held| {
                format!(", if {}", phrase::condition(ctx, held))
            });
            out.push(Step::new(
                depth,
                format!("when you do{only} (a trigger of its own):"),
            ));
            steps::targets(&inner, depth + 1, out);
            effects::list(&inner, list, depth + 1, out);
        }
        Effect::FlipCoin {
            who,
            win,
            lose,
            lose_first: _,
            until,
            won_as,
            heads,
            count,
        } => {
            let mut until = if *until {
                " until a flip is lost or they stop".to_owned()
            } else {
                String::new()
            };
            let more = generic::fields_text(
                ctx,
                &serde_json::Map::from_iter([
                    ("heads".to_owned(), serde_json::json!(heads)),
                    ("count".to_owned(), serde_json::json!(count)),
                ]),
            );
            if !more.is_empty() && more != "count 1" {
                let _ = write!(until, " ({more})");
            }
            let named = won_as.as_ref().map_or_else(String::new, |name| {
                format!(", the flips won called “{name}”")
            });
            out.push(Step::new(
                depth,
                phrase::verb(ctx, who, "flip", &format!("a coin{until}{named}")),
            ));
            under(ctx, "if the flip is won:".to_owned(), win, depth, out);
            under(ctx, "if the flip is lost:".to_owned(), lose, depth, out);
        }
        Effect::VillainousChoice {
            who,
            first,
            second,
            they: _,
        } => {
            out.push(Step::new(
                depth,
                phrase::verb(ctx, who, "face", "a villainous choice:"),
            ));
            effects::list(ctx, first, depth + 1, out);
            out.push(Step::new(depth + 1, "or:"));
            effects::list(ctx, second, depth + 1, out);
        }
        Effect::RollDice {
            who,
            sides,
            dice,
            choose,
            plus,
            highest,
            results,
            count,
        } => {
            let dice = count
                .as_ref()
                .map_or_else(|| dice.to_string(), |count| phrase::amount(ctx, count));
            let mut roll = if dice == "1" {
                format!("a d{sides}")
            } else {
                format!("{dice} d{sides}")
            };
            if *choose {
                roll += " and choose one result";
            }
            if *plus != Amount::Fixed(0) {
                let _ = write!(roll, " and add {}", phrase::amount(ctx, plus));
            }
            if let Some(highest) = highest {
                let _ = write!(
                    roll,
                    ", of which the highest {} count",
                    phrase::amount(ctx, highest)
                );
            }
            out.push(Step::new(depth, phrase::verb(ctx, who, "roll", &roll)));
            for row in results {
                let to = match row.to {
                    None => format!("{} or more", row.from),
                    Some(to) if to == row.from => to.to_string(),
                    Some(to) => format!("{} to {to}", row.from),
                };
                under(ctx, format!("on {to}:"), &row.effects, depth + 1, out);
            }
        }
        Effect::CreateEmblem { who, abilities } => {
            out.push(Step::new(
                depth,
                phrase::verb(ctx, who, "get", "an emblem with:"),
            ));
            for ability in abilities {
                steps::ability_into(ability, depth + 1, out);
            }
        }
        _ => return false,
    }
    true
}

/// An effect in one line.
#[allow(clippy::too_many_lines)] // one arm for every shape
pub(super) fn effect(ctx: &Ctx, effect: &Effect) -> Option<String> {
    let of = |what: &Ref| phrase::who(ctx, what);
    let act = |who: &Ref, verb: &str, rest: &str| phrase::verb(ctx, who, verb, rest);
    let cards = |count: &Amount| {
        if *count == Amount::one() {
            "the top card".to_owned()
        } else {
            format!("the top {} cards", phrase::amount(ctx, count))
        }
    };
    Some(match effect {
        Effect::Bind { what, bind, adds } => {
            if *adds {
                format!("{} joins “{bind}”", of(what))
            } else {
                format!("“{bind}” is {}", of(what))
            }
        }
        Effect::ChooseAtRandom { from, count, bind } => format!(
            "choose {} of {} at random, called “{bind}”",
            if *count == Amount::one() {
                "one".to_owned()
            } else {
                phrase::amount(ctx, count)
            },
            of(from)
        ),
        Effect::RevealUntil {
            who,
            filter,
            count,
            most,
            bind,
            revealed_as,
        } => {
            let most = most.as_ref().map_or_else(String::new, |most| {
                format!(", at most {} cards", phrase::amount(ctx, most))
            });
            let found = if *count == Amount::one() {
                phrase::a_card(ctx, filter)
            } else {
                format!(
                    "{} {}",
                    phrase::amount(ctx, count),
                    phrase::named_kind(ctx, filter, "card", true)
                )
            };
            act(
                who,
                "reveal",
                &format!(
                    "cards from the top of {} library until {found} is revealed{most}, called “{bind}”, all of them “{revealed_as}”",
                    phrase::whose(ctx, who)
                ),
            )
        }
        Effect::ExileTop {
            who,
            count,
            bind,
            sealed,
            bottom,
            r406_held_by: None,
        } => act(
            who,
            "exile",
            &format!(
                "{} of {} library{}, called “{bind}”",
                if *bottom {
                    cards(count).replacen("top", "bottom", 1)
                } else {
                    cards(count)
                },
                phrase::whose(ctx, who),
                if *sealed {
                    " face down, looked at by nobody"
                } else {
                    ""
                }
            ),
        ),
        Effect::RememberValue { value, slot, per } => format!(
            "remember {} as “{slot}”{}",
            phrase::amount(ctx, value),
            per.as_ref()
                .map_or_else(String::new, |per| format!(" for {}", of(per)))
        ),
        Effect::Remember {
            what,
            slot,
            per,
            ce7_on: None,
        } => format!(
            "remember {} as “{slot}”{}",
            of(what),
            per.as_ref()
                .map_or_else(String::new, |per| format!(" for {}", of(per)))
        ),
        Effect::Forget { slot } => format!("forget what is remembered as “{slot}”"),
        Effect::TapOrUntap { what } => format!("tap or untap {}", of(what)),
        Effect::BecomeLevel { level } => format!("it becomes level {level}"),
        Effect::CopyCard { who, what, bind } => {
            act(who, "copy", &format!("{}, called “{bind}”", of(what)))
        }
        Effect::Performed {
            action,
            who,
            times,
            card,
            value,
            to,
        } => {
            let mut text = format!("this counts as the action {}", generic::node(ctx, action));
            if *who != Ref::You {
                let _ = write!(text, " of {}", of(who));
            }
            if *times != Amount::one() {
                let _ = write!(text, ", {} times", phrase::amount(ctx, times));
            }
            if let Some(card) = card {
                let _ = write!(text, ", with {}", of(card));
            }
            if let Some(value) = value {
                let _ = write!(text, ", of {}", phrase::amount(ctx, value));
            }
            if let Some(to) = to {
                let _ = write!(text, ", to {}", of(to));
            }
            text
        }
        Effect::ChooseValue { who, kind, bind } => act(
            who,
            "choose",
            &format!("{}, called “{bind}”", value_kind(ctx, kind)),
        ),
        Effect::ExileHidden {
            what,
            held,
            sealed,
            bind: _,
        } => format!(
            "exile {} face down{}{}",
            of(what),
            if *held {
                ", for its controller to look at"
            } else {
                ""
            },
            if *sealed { ", looked at by nobody" } else { "" }
        ),
        Effect::BecomeCopy {
            what,
            of: copied,
            except,
            duration,
        } => {
            let except: Vec<String> = except
                .iter()
                .map(|change| parts::modification(ctx, change))
                .collect();
            let except = if except.is_empty() {
                String::new()
            } else {
                format!(", except it {}", except.join(" and "))
            };
            format!(
                "{} becomes a copy of {} {}{except}",
                of(what),
                of(copied),
                phrase::duration(duration)
            )
        }
        Effect::CopySpell {
            what,
            who,
            count,
            new_targets,
            except,
            each_target: None,
            each_player: false,
        } => {
            let mut text = act(who, "copy", &of(what));
            if *count != Amount::one() {
                let _ = write!(text, " {} times", phrase::amount(ctx, count));
            }
            if *new_targets {
                text += " and may choose new targets for the copy";
            }
            if !except.is_empty() {
                let changes: Vec<String> = except
                    .iter()
                    .map(|change| parts::modification(ctx, change))
                    .collect();
                let _ = write!(text, ", except it {}", changes.join(" and "));
            }
            text
        }
        Effect::CopyAbility {
            what,
            count,
            new_targets,
            each_target: None,
            each_player: false,
        } => {
            let mut text = format!("copy the ability {}", of(what));
            if *count != Amount::one() {
                let _ = write!(text, " {} times", phrase::amount(ctx, count));
            }
            if *new_targets {
                text += " and you may choose new targets for the copy";
            }
            text
        }
        Effect::PhaseOut {
            what,
            duration,
            tapped: false,
            r112_visit_roll: None,
            held: None,
        } => format!(
            "{} phases out{}",
            of(what),
            duration
                .as_ref()
                .map_or_else(String::new, |time| format!(" {}", phrase::duration(time)))
        ),
        Effect::ExchangeControl { what, duration } => format!(
            "exchange control of {} {}",
            what.iter().map(of).collect::<Vec<_>>().join(" and "),
            phrase::duration(duration)
        ),
        Effect::ExchangeLife { who, with } => {
            format!("{} and {} exchange life totals", of(who), of(with))
        }
        Effect::LoseGame { who } => act(who, "lose", "the game"),
        Effect::Solve { what } => format!("{} becomes solved", of(what)),
        Effect::Amass {
            who,
            subtype,
            count,
            bind: _,
        } => act(
            who,
            "amass",
            &format!("{}s {}", subtype.0, phrase::amount(ctx, count)),
        ),
        Effect::SacrificeUpTo {
            who,
            filter,
            count,
            bind: _,
        } => act(
            who,
            "sacrifice",
            &format!(
                "up to {} {}",
                phrase::amount(ctx, count),
                phrase::selectors(ctx, filter)
            ),
        ),
        Effect::R114StoreValue { value, slot } => {
            format!("store {} as “{slot}”", phrase::amount(ctx, value))
        }
        Effect::Meld {
            with,
            into,
            cle_attacking,
        } => format!(
            "exile this permanent and {}, then meld them into {into}{}",
            phrase::a_selector(ctx, with),
            if *cle_attacking { ", attacking" } else { "" }
        ),
        Effect::P160CastWithin {
            who,
            from,
            most,
            spell,
            total,
            free,
            bind: _,
        } => {
            let most = most.as_ref().map_or_else(
                || "any number of".to_owned(),
                |most| format!("up to {}", phrase::amount(ctx, most)),
            );
            let spells = spell.as_ref().map_or_else(
                || "spells".to_owned(),
                |spell| phrase::named_kind(ctx, spell, "spell", true),
            );
            let total = total.as_ref().map_or_else(String::new, |total| {
                format!(
                    " with total mana value {} or less",
                    phrase::amount(ctx, total)
                )
            });
            format!(
                "{} may cast {most} {spells}{total} from among {}{}",
                of(who),
                of(from),
                if *free {
                    " without paying their mana costs"
                } else {
                    ""
                }
            )
        }
        Effect::SetLife { who, amount } => format!(
            "the life total of {} becomes {}",
            of(who),
            phrase::amount(ctx, amount)
        ),
        Effect::ChangeTargets {
            what,
            to,
            onto,
            r115_who: None,
        } => new_targets(ctx, what, *to, onto.as_ref()),
        Effect::GainSuspend { what, unless_has } => format!(
            "{} gains suspend{}",
            of(what),
            if *unless_has {
                " if it doesn't have it"
            } else {
                ""
            }
        ),
        Effect::RemoveFromCombat { what, unblock } => format!(
            "remove {} from combat{}",
            of(what),
            if *unblock {
                ", and what it alone blocked becomes unblocked"
            } else {
                ""
            }
        ),
        Effect::Connive { what, count } => {
            format!("{} connives {}", of(what), phrase::amount(ctx, count))
        }
        Effect::JoinAttack { what, against } => format!(
            "{} is attacking{}",
            of(what),
            against
                .as_ref()
                .map_or_else(String::new, |at| format!(" {}", of(at)))
        ),
        Effect::ChooseWords {
            who,
            words,
            secret,
            about,
        } => act(
            who,
            "choose",
            &format!(
                "{}{}{}",
                words.join(" or "),
                if *secret { " in secret" } else { "" },
                about
                    .as_ref()
                    .map_or_else(String::new, |about| format!(" for {}", of(about)))
            ),
        ),
        _ => return None,
    })
}
