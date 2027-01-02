//! Words for the shapes of the rules that are used on few cards: what the card writer words only as part of a longer
//! sentence, or not at all.

use std::fmt::Write as _;

use super::phrase::{self, Ctx};
use super::{Step, effects, generic, parts, steps};
use crate::ability::Ability;
use crate::companion::{CardFact, DeckCondition};
use crate::cost::{Cost, CostItem};
use crate::effect::{Effect, NewTargets, ValueKind, VoteFor};
use crate::keyword::Keyword;
use crate::mana::ManaCostX;
use crate::modify::{
    Attacked, DraftRule, GameRule, ManaChange, Modification, SpellBenefit, SpendAs,
};
use crate::refs::{Pred, Ref, Selector};
use crate::spend::SpendFilter;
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
#[allow(clippy::too_many_lines)] // one arm for each amount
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
        Amount::DamageDealers { to, by, combat } => format!(
            "the number of {} that dealt {}damage to {} this turn",
            phrase::selectors(ctx, by),
            if *combat { "combat " } else { "" },
            phrase::who(ctx, to)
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
                format!(" from {} sources", source_kind(ctx, from))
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
        Amount::StartingLife(who) => {
            format!("{} starting life total", phrase::whose(ctx, who))
        }
        Amount::MostCommon { of, stat } => format!(
            "the number of {} that share the most common {}",
            phrase::selectors(ctx, of),
            generic::words(&format!("{stat:?}"))
        ),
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
        Condition::MaxSpeed(who) => phrase::verb(ctx, who, "have", "max speed"),
        Condition::AttackedThisCombat(Ref::You) => "you were attacked this combat".to_owned(),
        Condition::AttackedThisCombat(who) => {
            format!("{} was attacked this combat", phrase::who(ctx, who))
        }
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
        TriggerPattern::RingTempts { who, bearer } if bearer.0.is_empty() => {
            format!("the Ring tempts {}", by(who))
        }
        TriggerPattern::RingTempts { who, bearer } => format!(
            "the Ring tempts {} and they choose {} as their Ring-bearer",
            by(who),
            of(bearer)
        ),
        TriggerPattern::Visit {} => "you visit this Attraction".to_owned(),
        _ => return None,
    })
}

/// An event a replacement waits for.
pub(super) fn replace_when(ctx: &Ctx, when: &ReplaceWhen) -> Option<String> {
    if let ReplaceWhen::TurnedFaceUp { what } = when {
        return Some(format!(
            "{} would be turned face up",
            phrase::a_selector(ctx, what)
        ));
    }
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
#[allow(clippy::too_many_lines)] // one arm for each replacement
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
        ReplaceBy::PreventUpTo(most) => format!("prevent up to {most} of it"),
        ReplaceBy::PreventCounted(most) => {
            format!("prevent up to {} of it in all", phrase::amount(ctx, most))
        }
        ReplaceBy::MultiplyNext(factor) => {
            format!("the next such damage is {factor} times as much")
        }
        ReplaceBy::Subtract(less) => format!("it is {less} less"),
        ReplaceBy::Cap(most) => format!("it is at most {most}"),
        ReplaceBy::Redirect {
            to,
            next: true,
            optional,
        } => format!(
            "{}the next such damage is dealt to {} instead",
            if *optional { "you may have it: " } else { "" },
            phrase::who(ctx, to)
        ),
        ReplaceBy::RedirectCounted { most, to } => format!(
            "up to {} of it in all is dealt to {} instead",
            phrase::amount(ctx, most),
            phrase::who(ctx, to)
        ),
        ReplaceBy::BecomesChoice(ways) => {
            let ways: Vec<String> = ways
                .iter()
                .map(|changes| {
                    let changes: Vec<String> = changes
                        .iter()
                        .map(|change| parts::modification(ctx, change))
                        .collect();
                    changes.join(" and ")
                })
                .collect();
            format!("its controller chooses one: it {}", ways.join("; or it "))
        }
        ReplaceBy::WithCountersAnd {
            counter,
            count,
            mods,
            also,
        } => {
            let put = |kind, count| {
                format!(
                    "{} {} counters",
                    phrase::amount(ctx, count),
                    phrase::counter_text(kind)
                )
            };
            let mut text = format!("it enters with {}", put(counter, count));
            for more in also {
                let _ = write!(text, " and {}", put(&more.counter, &more.count));
            }
            for change in mods {
                let _ = write!(text, ", and it {}", parts::modification(ctx, change));
            }
            text
        }
        ReplaceBy::AsCopy {
            of,
            except,
            tapped,
            until_end_of_turn,
            must,
            counters,
            except_if,
            r109_embalmed,
            r707_when_you_do,
            r115_turned_up: false,
            r121_copied_counters: false,
        } if counters.is_empty()
            && except_if.is_empty()
            && r109_embalmed.is_empty()
            && r707_when_you_do.is_empty() =>
        {
            let mut text = format!(
                "it {} as a copy of {}",
                if *must { "enters" } else { "may enter" },
                phrase::a_selector(ctx, of)
            );
            if *tapped {
                text += ", tapped";
            }
            if *until_end_of_turn {
                text += ", until end of turn";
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
        Keyword::Companion(condition) => format!("companion if {}", deck_words(ctx, condition)),
        Keyword::EnchantPlayer { opponent } => if *opponent {
            "enchant opponent"
        } else {
            "enchant player"
        }
        .to_owned(),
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
        CostItem::Craft {
            filter,
            count,
            least,
            alike,
        } => {
            let mut text = format!(
                "exile {} from the battlefield or your graveyard",
                cards(count, filter)
            );
            if let Some(least) = least {
                let _ = write!(text, ", X is at least {least}");
            }
            match alike {
                Some(crate::cost::Alike::R702ShareCardType) => text += ", which share a card type",
                Some(_) => return None,
                None => {}
            }
            text
        }
        CostItem::XAtLeast(1) => "X can't be 0".to_owned(),
        CostItem::XAtLeast(least) => format!("X is at least {least}"),
        CostItem::XIs(count) => format!("X is {}", phrase::amount(ctx, count)),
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

/// The kind of source mana came from: "Treasure", "Snow"; by its fields where it is more than types.
fn source_kind(ctx: &Ctx, from: &SpendFilter) -> String {
    let plain = SpendFilter {
        supertypes: from.supertypes.clone(),
        subtypes: from.subtypes.clone(),
        ..SpendFilter::default()
    };
    let supertypes = from.supertypes.iter().map(|kind| generic::node(ctx, kind));
    let kinds: Vec<String> = supertypes
        .chain(from.subtypes.iter().map(|kind| kind.0.clone()))
        .collect();
    if kinds.is_empty() || plain != *from {
        return generic::node(ctx, from);
    }
    kinds.join(" or ")
}

/// What a companion asks of the starting deck (CR 702.139a).
fn deck_words(ctx: &Ctx, condition: &DeckCondition) -> String {
    let each = |of: &Selector| {
        format!(
            "each {} in your starting deck",
            phrase::named_kind(ctx, of, "card", false)
        )
    };
    match condition {
        DeckCondition::Each { of, has } => {
            format!(
                "{} is a {}",
                each(of),
                phrase::named_kind(ctx, has, "card", false)
            )
        }
        DeckCondition::Distinct { of } => format!("{} has a different name", each(of)),
        DeckCondition::ExtraCards(more) => {
            format!("your starting deck has at least {more} cards more than the minimum deck size")
        }
        DeckCondition::Has { of, fact } => format!(
            "{} has {}",
            each(of),
            match fact {
                CardFact::EvenManaValue => "an even mana value",
                CardFact::OddManaValue => "an odd mana value",
                CardFact::ActivatedAbility => "an activated ability",
                CardFact::NoRepeatedSymbol => "no mana symbol twice in its mana cost",
            }
        ),
        DeckCondition::SharedType { of } => format!("{} shares a card type", each(of)),
    }
}

/// A rule of a booster draft; `None` for one used on a single card.
fn draft(rule: DraftRule) -> Option<&'static str> {
    Some(match rule {
        DraftRule::FaceUp => "draft this card face up",
        DraftRule::NoteDraftedCount => {
            "reveal this card as you draft it and note how many cards you've drafted this draft round, this one included"
        }
        DraftRule::NotePasser => {
            "reveal this card as you draft it and note the player who passed it to you"
        }
        DraftRule::ChooseColorsAround => {
            "reveal this card as you draft it; the player to your right chooses a color, you choose another, then the player to your left chooses a third"
        }
        DraftRule::DraftWholePack => {
            "instead of drafting a card from a booster pack, you may draft each card in it; then you draft no more cards this draft round"
        }
        _ => return None,
    })
}

/// A rule of the game.
#[allow(clippy::too_many_lines)] // one arm for each rule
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
        GameRule::ManaProduced { what, who, change } => {
            let named = |mana: &mtg_core::mana::ManaType| parts::symbols(&[*mana]);
            let change = match change {
                ManaChange::OnlyType(to) => {
                    format!("is {} instead of any other type", named(to))
                }
                ManaChange::One(to) => {
                    format!("is one {} instead of any other type and amount", named(to))
                }
                ManaChange::SeveralToOne(to) => format!(
                    "of two or more is one {} instead of any other type and amount",
                    named(to)
                ),
                ManaChange::Times(factor) => format!("is {factor} times as much"),
                ManaChange::OnlyChosenColor => {
                    "is of one color that player chooses instead of any other type".to_owned()
                }
                ManaChange::OneChosenColor => {
                    "is one of a color that player chooses instead of any other type and amount"
                        .to_owned()
                }
                ManaChange::Convert { from, to } => {
                    format!("is {} where it would be {}", named(to), named(from))
                }
            };
            let who = match who {
                Ref::EachPlayer => "a player".to_owned(),
                Ref::Opponents => "an opponent".to_owned(),
                who => phrase::who(ctx, who),
            };
            format!(
                "the mana from {} that {who} taps for mana {change}",
                phrase::a_selector(ctx, what)
            )
        }
        GameRule::LookAtExiled { who, what, only } => {
            let cards = if what.0.is_empty() {
                "face-down cards in exile".to_owned()
            } else {
                phrase::named_kind(ctx, what, "card", true)
            };
            let only = only.as_ref().map_or_else(String::new, |only| {
                format!(", only {}", phrase::who(ctx, only))
            });
            format!(
                "{} may look at {cards} any time{only}",
                phrase::who(ctx, who)
            )
        }
        GameRule::Draft(rule) => return draft(*rule).map(str::to_owned),
        GameRule::AttackTax {
            who,
            attacked,
            attackers,
            mana,
            life,
            per,
            cost,
        } => {
            let one = phrase::the_one(ctx, attackers);
            let alone = one.is_some();
            let creatures = one.unwrap_or_else(|| {
                if attackers.0.is_empty() {
                    "creatures".to_owned()
                } else {
                    phrase::selectors(ctx, attackers)
                }
            });
            let (whom, they) = match who {
                Ref::EachPlayer => ("players".to_owned(), "they control"),
                Ref::You => ("you".to_owned(), "you control"),
                who => (phrase::who(ctx, who), "they control"),
            };
            let whom = match attacked {
                Attacked::Player => whom,
                Attacked::Planeswalkers => format!("planeswalkers of {whom}"),
                Attacked::Both => format!("{whom} or planeswalkers {they}"),
                Attacked::Permanents => format!("{whom} or permanents {they}"),
            };
            let mut price: Vec<String> = Vec::new();
            if *mana != ManaCostX::default() {
                price.push(format!("pays {mana}"));
            }
            if *life > 0 {
                price.push(format!("pays {life} life"));
            }
            if !cost.is_empty() {
                price.push(format!(
                    "pays this: {}",
                    parts::cost(ctx, &Cost(cost.clone()))
                ));
            }
            let each = if *per == Amount::one() {
                String::new()
            } else {
                format!(", times {}", phrase::amount(ctx, per))
            };
            format!(
                "{creatures} can't attack {whom} unless {} controller {}{}{each}",
                if alone { "its" } else { "their" },
                price.join(" and "),
                if alone { "" } else { " for each of them" },
            )
        }
        GameRule::IgnoreHexproof {
            by,
            what,
            players,
            shroud,
        } => {
            let covered: Vec<String> = [what, players]
                .into_iter()
                .flatten()
                .map(|one| phrase::who(ctx, one))
                .collect();
            format!(
                "{} may target {} as though without hexproof{}",
                phrase::who(ctx, by),
                covered.join(" and "),
                if *shroud { " or shroud" } else { "" }
            )
        }
        GameRule::LookAtFaceDown { who, what } => format!(
            "{} may look at face-down {} any time",
            phrase::who(ctx, who),
            phrase::selectors(ctx, what)
        ),
        GameRule::CantCastSpells { who, your_turn } => format!(
            "{} can't cast spells{}",
            match who {
                Ref::EachPlayer => "players".to_owned(),
                Ref::Opponents => "your opponents".to_owned(),
                who => phrase::who(ctx, who),
            },
            if *your_turn { " during your turn" } else { "" }
        ),
        _ => return None,
    })
}

/// A change of an object.
#[allow(clippy::too_many_lines)] // one arm for each modification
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
        Modification::SetPower(power) => format!("has base power {}", phrase::amount(ctx, power)),
        Modification::SetToughness(toughness) => {
            format!("has base toughness {}", phrase::amount(ctx, toughness))
        }
        Modification::RemoveType(kind) => {
            format!("isn't a {}", generic::words(&format!("{kind:?}")))
        }
        Modification::SetTypes(kinds) => format!(
            "is {} and no other card type",
            list(
                kinds
                    .iter()
                    .map(|kind| generic::words(&format!("{kind:?}")))
                    .collect()
            )
        ),
        Modification::AddSupertype(kind) => {
            format!("is also {}", generic::words(&format!("{kind:?}")))
        }
        Modification::SetName(name) => format!("is named {name}"),
        Modification::R2051RemoveSubtype(kind) => format!("isn't a {}", kind.0),
        Modification::Cle2SetArtifactTypes(kinds) => {
            format!("is {} and no other artifact type", subtypes(kinds))
        }
        Modification::KeywordsOf { from, keywords } => format!(
            "has each of these that one of {} has: {}",
            phrase::who(ctx, from),
            keywords
                .iter()
                .map(|one| parts::keyword(ctx, one))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Modification::SetCreatureTypesOf(of) => {
            format!(
                "has the creature types of {} and no others",
                phrase::who(ctx, of)
            )
        }
        Modification::SetLandTypesNthChosen(nth) => {
            format!("is of chosen basic land type {nth} and no other land type")
        }
        Modification::AddColors(colors) => format!(
            "is also {}",
            list(
                colors
                    .iter()
                    .map(|color| generic::words(&format!("{color:?}")))
                    .collect()
            )
        ),
        Modification::SetColorsChosen(name) if name == "mana" => {
            "is the color of that mana and no other color".to_owned()
        }
        Modification::SetColorsChosen(name) => {
            format!("is “{name}” and no other color")
        }
        Modification::SetCreatureTypesChosen(name) => {
            format!("is “{name}” and no other creature type")
        }
        Modification::AddCreatureTypeChosen(name) | Modification::AddLandTypeChosen(name) => {
            format!("is also “{name}”")
        }
        Modification::R707CopyOf { of, except } => {
            let changes: Vec<String> = except
                .iter()
                .map(|change| parts::modification(ctx, change))
                .collect();
            let but = if changes.is_empty() {
                String::new()
            } else {
                format!(", except it {}", changes.join(" and "))
            };
            format!("is a copy of {}{but}", phrase::who(ctx, of))
        }
        Modification::R6601KeywordX { keyword, count } => format!(
            "has {} X, where X is {}",
            parts::keyword(ctx, keyword)
                .trim_end_matches(|letter: char| letter.is_ascii_digit())
                .trim_end(),
            phrase::amount(ctx, count)
        ),
        Modification::LockKeyword(keyword) => {
            let keyword = parts::keyword(ctx, keyword);
            format!("loses {keyword} and can't have or gain it")
        }
        Modification::GainAbilitiesOfOnceEachTurn(of) => format!(
            "has the activated abilities of {}, each only once each turn",
            phrase::who(ctx, of)
        ),
        Modification::R111GainNonManaAbilitiesOf(of) => format!(
            "has the activated abilities of {} that aren't mana abilities",
            phrase::who(ctx, of)
        ),
        Modification::Ce7GainNonLoyaltyAbilitiesOf(of) => format!(
            "has the activated abilities of {} that aren't loyalty abilities",
            phrase::who(ctx, of)
        ),
        Modification::P160GainLoyaltyAbilitiesOf(of) => {
            format!("has the loyalty abilities of {}", phrase::who(ctx, of))
        }
        Modification::R6702GainActivatedAndTriggeredOf(of) => format!(
            "has the activated and triggered abilities printed on {}",
            phrase::who(ctx, of)
        ),
        Modification::R114StickerAbilitiesOf(of) => format!(
            "has the abilities of the ability stickers on {}",
            phrase::who(ctx, of)
        ),
        Modification::LosePrinted(ability) => format!("loses “{}”", in_a_line(ability)),
        Modification::R6601CantAttackPlayers(who) => format!(
            "can't attack {} or planeswalkers they control",
            phrase::who(ctx, who)
        ),
        Modification::CanBlockOnly(what) => {
            format!("can block only {}", phrase::selectors(ctx, what))
        }
        Modification::MinBlockers(count) => {
            format!("can't be blocked except by {count} or more creatures")
        }
        Modification::MaxBlockers(count) => {
            format!("can't be blocked by more than {count} creatures")
        }
        Modification::BlocksAdditional(count) => {
            format!("can block {count} more than one creature each combat")
        }
        Modification::BlocksAdditionalPer(count) => format!(
            "can block N more than one creature each combat, where N is {}",
            phrase::amount(ctx, count)
        ),
        _ => return None,
    })
}

/// A quality of an object, as the words after its noun.
#[allow(clippy::too_many_lines)] // one arm for each quality
pub(super) fn quality(ctx: &Ctx, pred: &Pred) -> Option<String> {
    let of = |amount: &Amount| phrase::amount(ctx, amount);
    Some(match pred {
        Pred::DamagedThisWay => "dealt damage this way".to_owned(),
        Pred::DamagedBy(by) => format!("dealt damage this turn by {}", phrase::who(ctx, by)),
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
        Pred::HasAttached(what) => match what.0.as_slice() {
            [Pred::This] => "that this permanent is attached to".to_owned(),
            [Pred::Is(of)] => format!("that {} is attached to", phrase::who(ctx, of)),
            [] => "with a permanent attached".to_owned(),
            _ => format!("with {} attached", phrase::a_selector(ctx, what)),
        },
        Pred::SameCard(of) => format!("that is the same card as {}", phrase::who(ctx, of)),
        Pred::BlockedThisTurnBy(by) => {
            format!("that was blocked this turn by {}", phrase::who(ctx, by))
        }
        Pred::SpentFrom { from, least } => {
            let kinds: Vec<String> = (from.subtypes.iter().map(|one| one.0.clone()))
                .chain((from.types.iter()).map(|one| generic::words(&format!("{one:?}"))))
                .collect();
            let plain = crate::spend::SpendFilter {
                types: from.types.clone(),
                subtypes: from.subtypes.clone(),
                ..crate::spend::SpendFilter::default()
            };
            if *from != plain || kinds.is_empty() {
                return None;
            }
            format!(
                "for which at least {least} mana of a {} source was spent",
                kinds.join(" or ")
            )
        }
        Pred::SharesTypeOf { with, types } => format!(
            "that is, like {}, {}",
            phrase::who(ctx, with),
            types
                .iter()
                .map(|one| generic::words(&format!("{one:?}")))
                .collect::<Vec<_>>()
                .join(" or ")
        ),
        Pred::FromSource(what) => {
            format!("whose source is {}", phrase::a_selector(ctx, what))
        }
        Pred::SharesType(with) => {
            format!("that shares a card type with {}", phrase::who(ctx, with))
        }
        Pred::ArrivedFrom(zone) => {
            format!("put there from {} this turn", phrase::zone_text(*zone))
        }
        Pred::CanGetCounter(kind) => format!(
            "that can have {} counters put on it",
            phrase::counter_text(kind)
        ),
        Pred::LeastAmong { stat, group } => format!(
            "with the least {} among {}",
            generic::words(&format!("{stat:?}")),
            phrase::selectors(ctx, group)
        ),
        _ => return None,
    })
}

/// What is chosen as a value: "a color".
fn value_kind(ctx: &Ctx, kind: &ValueKind) -> String {
    match kind {
        ValueKind::Color => "a color".to_owned(),
        ValueKind::Colors => "any number of colors".to_owned(),
        ValueKind::CreatureType => "a creature type".to_owned(),
        ValueKind::CreatureTypeExcept(but) => {
            let but: Vec<&str> = but.iter().map(String::as_str).collect();
            format!("a creature type other than {}", but.join(" or "))
        }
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
        Effect::Clash {
            who,
            win,
            lose,
            until,
            with,
        } => {
            let foe = with
                .as_ref()
                .map_or_else(|| "an opponent".to_owned(), |with| phrase::who(ctx, with));
            let again = if *until {
                ", again after each clash won"
            } else {
                ""
            };
            out.push(Step::new(
                depth,
                phrase::verb(ctx, who, "clash", &format!("with {foe}{again}")),
            ));
            under(ctx, "if the clash is won:".to_owned(), win, depth, out);
            under(ctx, "if the clash is not won:".to_owned(), lose, depth, out);
        }
        Effect::CastFromZone { otherwise, .. } if !otherwise.is_empty() => {
            let mut cast = effect.clone();
            if let Effect::CastFromZone { otherwise, .. } = &mut cast {
                otherwise.clear();
            }
            effects::push(ctx, &cast, depth, out);
            under(ctx, "if it isn't:".to_owned(), otherwise, depth, out);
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

/// "You manifest the top card of your library": cards put down as face-down creatures, of `count` from the top of a
/// library or those the effect names.
fn face_down(
    ctx: &Ctx,
    verb: &str,
    who: &Ref,
    (count, from, named): (&Amount, Option<&Ref>, Option<&Ref>),
    bind: Option<&String>,
) -> String {
    let what = named.map_or_else(
        || {
            let top = if *count == Amount::one() {
                "the top card".to_owned()
            } else {
                format!("the top {} cards", phrase::amount(ctx, count))
            };
            format!(
                "{top} of {} library",
                phrase::whose(ctx, from.unwrap_or(who))
            )
        },
        |named| phrase::who(ctx, named),
    );
    let named = bind.map_or_else(String::new, |name| format!(", called “{name}”"));
    phrase::verb(ctx, who, verb, &format!("{what}{named}"))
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
                format!("note {}, called “{bind}”", of(what))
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
            r406_held_by,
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
                match r406_held_by {
                    Some(holder) =>
                        format!(" face down, looked at only by {}", phrase::who(ctx, holder)),
                    None if *sealed => " face down, looked at by nobody".to_owned(),
                    None => String::new(),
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
            each_target,
            each_player,
        } => {
            let mut text = act(who, "copy", &of(what));
            if let Some(others) = each_target {
                let _ = write!(
                    text,
                    " for each other {}{} it could target",
                    phrase::selector(ctx, others),
                    if *each_player { " or player" } else { "" }
                );
            }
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
        Effect::RingTempts { who } => format!("the Ring tempts {}", of(who)),
        Effect::Learn { who } => act(
            who,
            "learn",
            "(take a Lesson from outside the game, or discard a card to draw one)",
        ),
        Effect::PlayerLooksAtTop {
            who,
            of: whose,
            count,
            bind,
        } => act(
            who,
            "look",
            &format!(
                "at {} of {} library, called “{bind}”",
                cards(count),
                phrase::whose(ctx, whose)
            ),
        ),
        Effect::R6702Distribute {
            among,
            counter,
            count,
        } => format!(
            "distribute {} {} counters among {}",
            phrase::amount(ctx, count),
            phrase::counter_text(counter),
            of(among)
        ),
        Effect::Vote {
            options,
            secret,
            bind,
            tally,
            up_to,
        } => {
            let secretly = if *secret { "secretly " } else { "" };
            let blank = if *up_to { "up to " } else { "" };
            let options = match options {
                VoteFor::Named(names) => names.join(" or "),
                VoteFor::Of(from) => format!("one of {}", of(from)),
                VoteFor::AnotherPlayer => "another player".to_owned(),
            };
            let mut text = format!("each player {secretly}votes for {blank}{options}");
            if let Some(name) = bind {
                let _ = write!(text, ", those with the most votes called “{name}”");
            }
            if let Some(name) = tally {
                let _ = write!(text, ", every vote cast called “{name}”");
            }
            text
        }
        Effect::CastFromZone {
            who,
            what,
            free,
            play,
            way: cast_way,
            rather,
            additional,
            transformed,
            spend_as,
            at_most,
            spell,
            bind,
            otherwise: _,
            must,
        } => {
            let does = if *play { "play" } else { "cast" };
            let mut text = if *must {
                act(who, does, &of(what))
            } else {
                format!("{} may {does} {}", of(who), of(what))
            };
            if *transformed {
                text += " transformed";
            }
            if let Some(cast_way) = cast_way {
                let way = match cast_way {
                    CastWay::FaceDown | CastWay::R6008FaceDown => "face down".to_owned(),
                    CastWay::Suspend => "as its suspend lets it".to_owned(),
                    CastWay::R122SuspendCost => "for its suspend cost".to_owned(),
                    other => {
                        let name = generic::words(&format!("{other:?}"));
                        format!("for its {name} cost")
                    }
                };
                text.push(' ');
                text += &way;
            }
            if *free {
                text += " without paying its mana cost";
            }
            if let Some(paid) = rather {
                let _ = write!(
                    text,
                    ", with the cost {} rather than its mana cost",
                    parts::cost(ctx, paid)
                );
            }
            if let Some(paid) = additional {
                let _ = write!(
                    text,
                    ", with the cost {} in addition to its other costs",
                    parts::cost(ctx, paid)
                );
            }
            text += match spend_as {
                SpendAs::Normal => "",
                SpendAs::AnyColor => ", with mana spent as though it were of any color",
                SpendAs::AnyType => ", with mana of any type",
                SpendAs::ColorlessAsAnyColor => {
                    ", with colorless mana spent as though it were of any color"
                }
                SpendAs::SnowAsAnyColor => {
                    ", with mana from snow sources spent as though it were of any color"
                }
            };
            if let Some(most) = at_most {
                let _ = write!(
                    text,
                    ", as a spell with mana value {} or less",
                    phrase::amount(ctx, most)
                );
            }
            if let Some(spell) = spell {
                let _ = write!(
                    text,
                    ", if the spell is {}",
                    phrase::named_kind(ctx, spell, "spell", false)
                );
            }
            if *must {
                text += ", if able";
            }
            if let Some(name) = bind {
                let _ = write!(text, ", called “{name}”");
            }
            text
        }
        Effect::RemoveAllCounters { from, counter } => {
            let kind = counter.as_ref().map_or_else(String::new, |kind| {
                format!("{} ", phrase::counter_text(kind))
            });
            format!("remove all {kind}counters from {}", of(from))
        }
        Effect::MultiplyCounters {
            on,
            counter,
            factor,
        } => {
            let kind = counter.as_ref().map_or_else(
                || "counters of each kind".to_owned(),
                |kind| format!("{} counters", phrase::counter_text(kind)),
            );
            format!("{} gets {factor} times as many {kind} as it has", of(on))
        }
        Effect::Suspect { what } => format!("suspect {}", of(what)),
        Effect::Unsuspect { what } => format!("{} is no longer suspected", of(what)),
        Effect::TurnFaceUp { what } => format!("turn {} face up", of(what)),
        Effect::Plot { what } => format!("{} becomes plotted", of(what)),
        Effect::Unattach { what } => format!("unattach {}", of(what)),
        Effect::Incubate { who, count } => act(who, "incubate", &phrase::amount(ctx, count)),
        Effect::PutCountersOf {
            on,
            of: from,
            each,
            one_kind,
            per_kind: None,
            put: false,
            absent_only,
            by: None,
        } => {
            let many = each
                .as_ref()
                .map_or_else(|| "as many".to_owned(), |each| phrase::amount(ctx, each));
            let kinds = if *one_kind {
                "counters of one kind you choose among those"
            } else {
                "counters of each kind"
            };
            let only = if *absent_only {
                ", where it has none of the kind"
            } else {
                ""
            };
            format!(
                "put {many} {kinds} that {} has on {}{only}",
                of(from),
                of(on)
            )
        }
        Effect::Manifest {
            who,
            count,
            from,
            cards: named,
            bind,
        } => face_down(
            ctx,
            "manifest",
            who,
            (count, from.as_ref(), named.as_ref()),
            bind.as_ref(),
        ),
        Effect::Cloak {
            who,
            count,
            from,
            cards: named,
            bind,
        } => face_down(
            ctx,
            "cloak",
            who,
            (count, from.as_ref(), named.as_ref()),
            bind.as_ref(),
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: every shape of a rule has words of its own on the sheet, with all its parts told, and no step of these shows
    //! the name a shape has in the card files.
    use rstest::rstest;

    use super::*;
    use crate::read::{ability_steps, unphrased_shapes};

    #[rstest]
    #[case::card_types(r#"{"SetTypes":["Land"]}"#, "is land and no other card type")]
    #[case::colors_added(r#"{"AddColors":["Black","Red"]}"#, "is also black and red")]
    #[case::power_alone(r#"{"SetPower":0}"#, "has base power 0")]
    #[case::creature_types_of(
        r#"{"SetCreatureTypesOf":{"Target":0}}"#,
        "has the creature types of the target and no others"
    )]
    #[case::copy_with_changes(
        r#"{"R707CopyOf":{"of":{"Target":0},"except":[{"AddKeyword":"Flying"}]}}"#,
        "is a copy of the target, except it gains flying"
    )]
    #[case::blocks_only(
        r#"{"CanBlockOnly":[{"HasKeyword":"Flying"}]}"#,
        "can block only permanents with flying"
    )]
    #[case::more_blockers(
        r#"{"MinBlockers":3}"#,
        "can't be blocked except by 3 or more creatures"
    )]
    fn a_change_has_words(#[case] json: &str, #[case] shown: &str) {
        let change: Modification = serde_json::from_str(json).unwrap();
        assert_eq!(parts::modification(&Ctx::none(), &change), shown);
    }

    #[rstest]
    #[case::shield(r#"{"PreventUpTo":3}"#, "prevent up to 3 of it")]
    #[case::counted_shield(r#"{"PreventCounted":"X"}"#, "prevent up to X of it in all")]
    #[case::less(r#"{"Subtract":1}"#, "it is 1 less")]
    #[case::next_dealt_elsewhere(
        r#"{"Redirect":{"to":"This","next":true}}"#,
        "the next such damage is dealt to this permanent instead"
    )]
    #[case::counters_and_more(
        r#"{"WithCountersAnd":{"counter":"+1/+1","count":2,"mods":[{"AddKeyword":"Flying"}]}}"#,
        "it enters with 2 +1/+1 counters, and it gains flying"
    )]
    #[case::one_of_these(
        r#"{"BecomesChoice":[[{"SetPT":{"power":5,"toughness":1}}],[{"SetPT":{"power":1,"toughness":5}}]]}"#,
        "its controller chooses one: it has base power and toughness 5/1; or it has base power and toughness 1/5"
    )]
    #[case::as_a_copy(
        r#"{"AsCopy":{"of":[{"Type":"Creature"}],"tapped":true,"except":[{"AddSubtype":"Zombie"}]}}"#,
        "it may enter as a copy of a creature, tapped, except it is also a Zombie"
    )]
    fn a_replacement_has_words(#[case] json: &str, #[case] shown: &str) {
        let by: ReplaceBy = serde_json::from_str(json).unwrap();
        let mut out = Vec::new();
        parts::replace_by(&Ctx::none(), &by, 0, &mut out);
        let texts: Vec<&str> = out.iter().map(|step| step.text.as_str()).collect();
        assert_eq!(texts, [shown]);
    }

    #[rstest]
    #[case::treasures(
        r#"{"ManaSpent":{"of":null,"from":{"subtypes":["Treasure"]}}}"#,
        "the amount of mana from Treasure sources spent to cast it"
    )]
    #[case::most_common(
        r#"{"MostCommon":{"of":[{"Type":"Creature"}],"stat":"CreatureType"}}"#,
        "the number of creatures that share the most common creature type"
    )]
    #[case::starting_life(r#"{"StartingLife":"You"}"#, "your starting life total")]
    fn an_amount_has_words(#[case] json: &str, #[case] shown: &str) {
        let value: Amount = serde_json::from_str(json).unwrap();
        assert_eq!(phrase::amount(&Ctx::none(), &value), shown);
    }

    #[rstest]
    #[case::least(
        r#"[{"Type":"Creature"},{"LeastAmong":{"stat":"Power","group":[{"Type":"Creature"}]}}]"#,
        "creature with the least power among creatures"
    )]
    #[case::shares(
        r#"[{"Type":"Creature"},{"SharesType":"This"}]"#,
        "creature that shares a card type with this permanent"
    )]
    #[case::damaged(
        r#"[{"Type":"Creature"},{"DamagedBy":"This"}]"#,
        "creature dealt damage this turn by this permanent"
    )]
    #[case::damaged_this_way(
        r#"[{"Type":"Creature"},"DamagedThisWay"]"#,
        "creature dealt damage this way"
    )]
    #[case::shares_none(
        r#"[{"Type":"Creature"},{"Not":{"SharesType":"This"}}]"#,
        "creature that shares no card type with this permanent"
    )]
    #[case::attached(
        r#"[{"Type":"Creature"},{"HasAttached":["This"]}]"#,
        "creature that this permanent is attached to"
    )]
    fn a_quality_has_words(#[case] json: &str, #[case] shown: &str) {
        let objects: Selector = serde_json::from_str(json).unwrap();
        assert_eq!(phrase::selector(&Ctx::none(), &objects), shown);
    }

    #[rstest]
    #[case::abilities(
        r#"{"ActivateKind":{"kind":"Every","sources":[{"Type":"Artifact"}]}}"#,
        "activated abilities of artifacts can't be activated"
    )]
    #[case::loyalty(
        r#"{"ActivateKind":{"kind":"Loyalty"}}"#,
        "players can't activate loyalty abilities"
    )]
    #[case::costs(
        r#"{"PayCosts":{"life":true,"sacrifice":[{"Type":"Creature"}],"but_mana_abilities":true}}"#,
        "players can't pay life or sacrifice creatures to cast spells or to activate abilities that aren't mana abilities"
    )]
    fn a_prohibition_has_words(#[case] action: &str, #[case] shown: &str) {
        let json = format!(r#"{{"Cant":{{"who":"EachPlayer","action":{action}}}}}"#);
        let rule: GameRule = serde_json::from_str(&json).unwrap();
        assert_eq!(parts::rule(&Ctx::none(), &rule), shown);
    }

    #[rstest]
    #[case::drafted(r#"{"Draft":"FaceUp"}"#, "draft this card face up")]
    #[case::attack_tax(
        r#"{"AttackTax":{"attacked":"Both","mana":"{2}"}}"#,
        "creatures can't attack you or planeswalkers you control unless their controller pays {2} for each of them"
    )]
    #[case::attack_cost(
        r#"{"AttackTax":{"attacked":"Player","attackers":[{"Color":"Green"},{"Type":"Creature"}],"cost":[{"Sacrifice":{"filter":[{"Type":"Land"}]}}]}}"#,
        "green creatures can't attack you unless their controller pays this: sacrifice a land for each of them"
    )]
    #[case::attack_cost_of_one(
        r#"{"AttackTax":{"who":"EachPlayer","attacked":"Both","attackers":["This"],"cost":[{"Sacrifice":{"filter":[{"Type":"Land"}]}}]}}"#,
        "this permanent can't attack players or planeswalkers they control unless its controller pays this: sacrifice a land"
    )]
    #[case::shroud(
        r#"{"IgnoreHexproof":{"by":"You","what":"This","shroud":true}}"#,
        "you may target this permanent as though without hexproof or shroud"
    )]
    fn a_rule_has_words(#[case] json: &str, #[case] shown: &str) {
        let rule: GameRule = serde_json::from_str(json).unwrap();
        assert_eq!(parts::rule(&Ctx::none(), &rule), shown);
    }

    #[rstest]
    #[case::fact(
        r#"{"Has":{"of":[{"Not":{"Type":"Land"}}],"fact":"OddManaValue"}}"#,
        "companion if each nonland card in your starting deck has an odd mana value"
    )]
    #[case::larger(
        r#"{"ExtraCards":20}"#,
        "companion if your starting deck has at least 20 cards more than the minimum deck size"
    )]
    #[case::names(
        r#"{"Distinct":{}}"#,
        "companion if each card in your starting deck has a different name"
    )]
    fn a_companion_says_what_it_asks(#[case] condition: &str, #[case] shown: &str) {
        let json = format!(r#"{{"Companion":{condition}}}"#);
        let keyword: Keyword = serde_json::from_str(&json).unwrap();
        assert_eq!(parts::keyword(&Ctx::none(), &keyword), shown);
    }

    #[rstest]
    #[case::ring(r#"{"RingTempts":{}}"#, &["the Ring tempts you"])]
    #[case::clash(
        r#"{"Clash":{"win":[{"Draw":{}}]}}"#,
        &["you clash with an opponent", "if the clash is won:", "draw a card"]
    )]
    #[case::manifest(r#"{"Manifest":{}}"#, &["manifest the top card of your library"])]
    #[case::cloak_named(r#"{"Cloak":{"cards":"This"}}"#, &["you cloak this spell"])]
    #[case::incubate(r#"{"Incubate":{"count":2}}"#, &["incubate 2"])]
    #[case::counters_gone(
        r#"{"RemoveAllCounters":{"from":"This"}}"#,
        &["remove all counters from this spell"]
    )]
    #[case::counters_doubled(
        r#"{"MultiplyCounters":{"on":"This","counter":"+1/+1","factor":2}}"#,
        &["double the number of +1/+1 counters on this spell"]
    )]
    #[case::cast_or_else(
        r#"{"CastFromZone":{"what":"This","free":true,"otherwise":[{"Draw":{}}]}}"#,
        &["you may cast this spell without paying its mana cost", "if it isn't:", "draw a card"]
    )]
    #[case::vote(
        r#"{"Vote":{"options":{"Named":["time","knowledge"]}}}"#,
        &["starting with you, each player votes for time or knowledge"]
    )]
    #[case::secret_vote_on_players(
        r#"{"Vote":{"options":"AnotherPlayer","secret":true,"as":"most"}}"#,
        &["each player secretly votes for another player, those with the most votes called the voted choice"]
    )]
    fn an_effect_has_words(#[case] effect: &str, #[case] shown: &[&str]) {
        let json = format!(r#"{{"Spell":{{"effects":[{effect}]}}}}"#);
        let ability: Ability = serde_json::from_str(&json).unwrap();
        let steps = ability_steps(&ability);
        let texts: Vec<&str> = steps.iter().map(|step| step.text.as_str()).collect();
        assert_eq!(texts, shown);
        assert_eq!(unphrased_shapes(&ability), Vec::<String>::new());
    }

    #[test]
    fn every_term_of_a_card_cast_from_another_zone_is_told() {
        let json = r#"{"CastFromZone":{"what":"This","rather":[{"PayLife":2}],"transformed":true,"spend_as":"AnyType","must":true}}"#;
        let cast: Effect = serde_json::from_str(json).unwrap();
        let shown = effect(&Ctx::none(), &cast).unwrap();
        for term in [
            "cast this permanent transformed",
            "pay 2 life rather than its mana cost",
            "mana of any type",
            "if able",
        ] {
            assert!(shown.contains(term), "{shown:?} lacks {term:?}");
        }
    }

    #[rstest]
    #[case::of_the_event(r#""Triggering""#, "", "the one that triggered this")]
    #[case::a_target(
        r#"{"Target":0}"#,
        r#""targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"#,
        "the targeted creature"
    )]
    #[case::a_player(
        r#"{"Target":0}"#,
        r#""targets":[{"what":"Player"}],"#,
        "the targeted player"
    )]
    #[case::an_ability(r#"{"SourceOf":{"Target":0}}"#, "", "the source of that ability")]
    fn a_noted_object_is_named_by_what_it_is(
        #[case] what: &str,
        #[case] targets: &str,
        #[case] named: &str,
    ) {
        let json = format!(
            r#"{{"Spell":{{{targets}"effects":[{{"Bind":{{"what":{what},"as":"n1"}}}},{{"Tap":{{"what":{{"Bound":"n1"}}}}}}]}}}}"#
        );
        let ability: Ability = serde_json::from_str(&json).unwrap();
        let last = ability_steps(&ability).pop().unwrap();
        assert_eq!(last.text, format!("tap {named}"));
    }
}
