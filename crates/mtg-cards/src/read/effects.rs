//! Effects as steps: the common ones in a sentence, the ones that hold other effects as an indented block, and every
//! other effect by its variant and fields.

use std::fmt::Write as _;

use super::phrase::{self, Ctx};
use super::{Step, steps, written};
use super::{generic, more, parts};
use crate::card::TokenSpec;
use crate::effect::{
    Destination, Effect, FaceDownPiles, MOST_PASSES, Mode, NewTargets, Order, Place, TokenRef,
    ValueKind,
};
use crate::refs::{Bounds, Ref, Selector, TargetSet};
use crate::value::{Amount, Cmp, Condition};

/// Adds the steps of one effect at a depth.
pub(super) fn push(ctx: &Ctx, effect: &Effect, depth: u8, out: &mut Vec<Step>) {
    if block(ctx, effect, depth, out) || more::block(ctx, effect, depth, out) {
        return;
    }
    let line = cards(ctx, effect)
        .or_else(|| found(ctx, effect))
        .or_else(|| permanents(ctx, effect))
        .or_else(|| counters(ctx, effect))
        .or_else(|| game(ctx, effect));
    match line {
        Some(text) if !text.contains(written::RAW) => out.push(Step::new(depth, text)),
        line => match (written::effect(ctx, effect), line) {
            (Some(text), _) | (None, Some(text)) => out.push(Step::new(depth, text)),
            (None, None) => match more::effect(ctx, effect) {
                Some(text) => out.push(Step::new(depth, text)),
                None => generic::effect(ctx, effect, depth, out),
            },
        },
    }
}

/// Adds the steps of a list of effects.
pub(super) fn list(ctx: &Ctx, effects: &[Effect], depth: u8, out: &mut Vec<Step>) {
    for effect in effects {
        push(ctx, effect, depth, out);
    }
}

/// A player's action: "draw 2 cards" for you, "each opponent draws 2 cards" for anyone else.
fn act(ctx: &Ctx, player: &Ref, verb: &str, rest: &str) -> String {
    let tail = if rest.is_empty() {
        String::new()
    } else {
        format!(" {rest}")
    };
    if player.is_you() {
        format!("{verb}{tail}")
    } else {
        phrase::verb(ctx, player, verb, rest)
    }
}

/// "one" for the article of a count: "choose one of", not "choose a of".
fn one_or(count: String) -> String {
    if count == "a" {
        "one".to_owned()
    } else {
        count
    }
}

/// The effects that find, name or choose a card or a value and cast what they found: "exile cards from the top of your
/// library until a nonland card is exiled", "choose a number from 0 to 2", "you may cast it without paying its mana cost".
fn found(ctx: &Ctx, effect: &Effect) -> Option<String> {
    Some(match effect {
        Effect::ExileUntil {
            who,
            filter,
            total: None,
            r120_count: None,
            bind,
            ..
        } => act(
            ctx,
            who,
            "exile",
            &format!(
                "cards from the top of {} library until {} is exiled, called “{bind}”",
                phrase::whose(ctx, who),
                phrase::a_card(ctx, filter)
            ),
        ),
        Effect::Let { bind, amount } => {
            format!("“{bind}” is {}", phrase::amount(ctx, amount))
        }
        Effect::CastFromZone {
            who,
            what,
            free,
            play: false,
            way: None,
            rather: None,
            additional: None,
            transformed: false,
            spend_as,
            otherwise,
            must,
            at_most,
            spell,
            ..
        } if spend_as.is_normal() && otherwise.is_empty() => {
            let mut free = if *free {
                " without paying its mana cost".to_owned()
            } else {
                String::new()
            };
            if let Some(most) = at_most {
                let _ = write!(
                    free,
                    ", as a spell with mana value {} or less",
                    phrase::amount(ctx, most)
                );
            }
            if let Some(spell) = spell {
                let _ = write!(
                    free,
                    ", if the spell is {}",
                    phrase::named_kind(ctx, spell, "spell", false)
                );
            }
            let what = phrase::who(ctx, what);
            if *must {
                format!(
                    "{} {what}{free} if able",
                    phrase::verb(ctx, who, "cast", "")
                )
            } else {
                format!("{} may cast {what}{free}", phrase::who(ctx, who))
            }
        }
        Effect::ChooseValue {
            who,
            kind: ValueKind::Number(low, high),
            bind,
        } => act(
            ctx,
            who,
            "choose",
            &format!(
                "a number from {} to {}, called “{bind}”",
                phrase::amount(ctx, low),
                phrase::amount(ctx, high)
            ),
        ),
        Effect::ChooseValue {
            who,
            kind: ValueKind::Options(words),
            bind,
        } => act(
            ctx,
            who,
            "choose",
            &format!("{}, called “{bind}”", words.join(" or ")),
        ),
        _ => return None,
    })
}

/// "any number of", "up to 2", "a": how many a choice allows.
fn bounds(ctx: &Ctx, bounds: &Bounds) -> String {
    match (&bounds.min, &bounds.max) {
        (Amount::Fixed(1), Some(Amount::Fixed(1))) => "a".to_owned(),
        (Amount::Fixed(0), Some(most)) => format!("up to {}", phrase::amount(ctx, most)),
        (Amount::Fixed(0), None) => "any number of".to_owned(),
        (least, Some(most)) if least == most => phrase::amount(ctx, least),
        (least, Some(most)) => format!(
            "{} to {}",
            phrase::amount(ctx, least),
            phrase::amount(ctx, most)
        ),
        (least, None) => format!("at least {}", phrase::amount(ctx, least)),
    }
}

/// What no two of the cards found or chosen may share: " with different names", " with different mana values".
fn differing(ctx: &Ctx, names: bool, rule: Option<&TargetSet>) -> String {
    let names = names.then_some(&TargetSet::DifferentNames);
    let mut shown = String::new();
    for rule in names.into_iter().chain(rule) {
        let _ = write!(shown, " {}", phrase::together(ctx, rule));
    }
    shown
}

/// The cards a discard takes: "a card", or "a creature card" when a filter limits them.
fn discarded(ctx: &Ctx, count: &Amount, filter: Option<&Selector>) -> String {
    let Some(filter) = filter else {
        return phrase::counted(ctx, count, "card");
    };
    let what = phrase::selector(ctx, filter);
    match count {
        Amount::Fixed(1) => format!("a {what} card"),
        other => format!("{} {what} cards", phrase::amount(ctx, other)),
    }
}

/// A discard, with the player who chooses the cards when it is not the one who discards.
fn discard_text(ctx: &Ctx, effect: &Effect) -> Option<String> {
    let Effect::Discard {
        who,
        count,
        random,
        filter,
        by,
        optional,
        ..
    } = effect
    else {
        return None;
    };
    let at_random = if *random { " at random" } else { "" };
    let cards = discarded(ctx, count, filter.as_ref());
    let may = if *optional { " (may be none)" } else { "" };
    let chosen = by.as_ref().map_or_else(
        || may.to_owned(),
        |by| format!(" chosen by {}{may}", phrase::who(ctx, by)),
    );
    Some(act(
        ctx,
        who,
        "discard",
        &format!("{cards}{at_random}{chosen}"),
    ))
}

/// "look at their hand", "look at a card in their hand": a look at a hand or at one card of it.
fn look_at_hand(ctx: &Ctx, of: &Ref, only: Option<&Ref>) -> String {
    let hand = format!("{} hand", phrase::whose(ctx, of));
    only.map_or_else(
        || format!("look at {hand}"),
        |only| format!("look at {} in {hand}", phrase::who(ctx, only)),
    )
}

/// The effects about cards in hands and libraries, and about life and damage.
#[allow(clippy::too_many_lines)] // one arm for every shape
fn cards(ctx: &Ctx, effect: &Effect) -> Option<String> {
    Some(match effect {
        Effect::Draw { who, count, .. } => {
            act(ctx, who, "draw", &phrase::counted(ctx, count, "card"))
        }
        Effect::Discard { .. } => discard_text(ctx, effect)?,
        Effect::Mill { who, count, .. } => {
            act(ctx, who, "mill", &phrase::counted(ctx, count, "card"))
        }
        Effect::Scry { who, count } => act(ctx, who, "scry", &phrase::amount(ctx, count)),
        Effect::Surveil { who, count, .. } => act(ctx, who, "surveil", &phrase::amount(ctx, count)),
        Effect::GainLife { who, amount } => act(
            ctx,
            who,
            "gain",
            &format!("{} life", phrase::amount(ctx, amount)),
        ),
        Effect::LoseLife { who, amount } => act(
            ctx,
            who,
            "lose",
            &format!("{} life", phrase::amount(ctx, amount)),
        ),
        Effect::DealDamage {
            source,
            to,
            amount,
            excess,
            unpreventable,
        } => {
            let mut damage = format!(
                "{} damage to {}",
                phrase::amount(ctx, amount),
                phrase::who(ctx, to)
            );
            if *unpreventable {
                damage += " that can't be prevented";
            }
            if let Some(excess) = excess {
                let _ = write!(
                    damage,
                    "; its excess damage: {}",
                    generic::node(ctx, excess)
                );
            }
            match source {
                Some(source) => format!("{} deals {damage}", phrase::who(ctx, source)),
                None => format!("deal {damage}"),
            }
        }
        Effect::LookAtHand { of, only } => look_at_hand(ctx, of, only.as_ref()),
        Effect::LookAtFaceDown { what } => format!("look at {}", phrase::who(ctx, what)),
        Effect::Reveal { what } => format!("reveal {}", phrase::who(ctx, what)),
        Effect::Shuffle { who } => act(
            ctx,
            who,
            "shuffle",
            &format!("{} library", phrase::whose(ctx, who)),
        ),
        Effect::LookAtTop { who, count, .. } => {
            let top = if *count == Amount::one() {
                "top card".to_owned()
            } else {
                format!("top {} cards", phrase::amount(ctx, count))
            };
            act(
                ctx,
                who,
                "look",
                &format!("at the {top} of {} library", phrase::whose(ctx, who)),
            )
        }
        Effect::Search {
            who,
            of,
            zone,
            also,
            filter,
            count,
            reveal,
            distinct,
            differ,
            ..
        } => act(
            ctx,
            who,
            "search",
            &format!(
                "{} {} for {} {}{}{}",
                phrase::whose(ctx, of.as_ref().unwrap_or(who)),
                std::iter::once(zone)
                    .chain(also)
                    .map(|zone| phrase::zone_text(*zone).trim_start_matches("a "))
                    .collect::<Vec<_>>()
                    .join(" and "),
                bounds(ctx, count),
                found_cards(ctx, filter, count),
                differing(ctx, *distinct, differ.as_ref()),
                match (*reveal, bounds(ctx, count) == "a") {
                    (false, _) => "",
                    (true, true) => " and reveal it",
                    (true, false) => " and reveal them",
                }
            ),
        ),
        Effect::Seek { who, filter, count } => act(
            ctx,
            who,
            "seek",
            &match count {
                Amount::Fixed(1) => phrase::a_card(ctx, filter),
                other => format!(
                    "{} {}",
                    phrase::amount(ctx, other),
                    phrase::named_kind(ctx, filter, "card", true)
                ),
            },
        ),
        Effect::Choose {
            who,
            from,
            count,
            bind,
            rest_as,
            differ,
            ..
        } => act(
            ctx,
            who,
            "choose",
            &format!(
                "{}{}, called \u{201c}{bind}\u{201d}{}",
                chosen_of(ctx, from, count),
                differing(ctx, false, differ.as_ref()),
                rest_as.as_ref().map_or_else(String::new, |rest| format!(
                    ", and the others \u{201c}{rest}\u{201d}"
                ))
            ),
        ),
        Effect::ChangeTargets {
            what,
            to,
            onto: None,
            r115_who: None,
        } => {
            let to = match to {
                NewTargets::Another => "to another legal target, a player or an object",
                NewTargets::AnotherPlayer => "to another player",
                NewTargets::Clread22AnotherCreature => "to another creature",
                _ => return None,
            };
            format!("change the target of {} {to}", phrase::who(ctx, what))
        }
        _ => return None,
    })
}

/// "one instant card in target player's hand", "2 of “top”": what a choice picks from.
fn chosen_of(ctx: &Ctx, from: &Ref, count: &Bounds) -> String {
    let many = one_or(bounds(ctx, count));
    match (from, many.as_str()) {
        (_, "up to 0") => format!("none of {}", phrase::who(ctx, from)),
        (Ref::Each(objects), "one") => format!("one {}", phrase::selector(ctx, objects)),
        (Ref::Each(objects), many) => {
            format!("{many} of the {}", phrase::selectors(ctx, objects))
        }
        (_, many) => format!("{many} of {}", phrase::who(ctx, from)),
    }
}

/// "basic land cards" or "a creature card": what a search finds, in the plural when it may find more than one.
fn found_cards(ctx: &Ctx, filter: &Selector, count: &Bounds) -> String {
    phrase::named_kind(ctx, filter, "card", bounds(ctx, count) != "a")
}

/// "you may pay {2}", "you may discard a card": a player who may pay a cost.
fn may_pay(ctx: &Ctx, who: &Ref, cost: &str) -> String {
    let who = phrase::who(ctx, who);
    if cost.starts_with('{') {
        format!("{who} may pay {cost}")
    } else {
        format!("{who} may {cost}")
    }
}

/// "1 token", "X tokens" or "tokens equal to the number of ...": how many tokens.
fn tokens(ctx: &Ctx, count: &Amount) -> String {
    match count {
        Amount::Fixed(1) => "1 token".to_owned(),
        other => phrase::counted(ctx, other, "token"),
    }
}

/// What a sacrifice takes: "this permanent", "a creature", "2 creatures".
fn sacrificed(ctx: &Ctx, count: &Amount, filter: &Selector) -> String {
    let what = phrase::selector(ctx, filter);
    if what.starts_with("this ") {
        what
    } else {
        format!("{} {what}", bounds_of_count(ctx, count))
    }
}

/// "tapped under your control": how a permanent enters.
fn entering(ctx: &Ctx, tapped: bool, under: Option<&Ref>, transformed: bool) -> String {
    let under = under.map(|player| format!(" under {} control", phrase::whose(ctx, player)));
    format!(
        "{}{}{}",
        if tapped { " tapped" } else { "" },
        if transformed { " transformed" } else { "" },
        under.unwrap_or_default()
    )
}

/// "note the name of it and put it onto the battlefield face down as a 3/3 creature with \"...\"".
fn r6008_face_down_as(
    what: &str,
    (power, toughness): (i32, i32),
    rules: &[crate::ability::Ability],
    note_name: bool,
) -> String {
    let quoted: Vec<String> = rules
        .iter()
        .map(|rule| {
            format!(
                "\"{}\"",
                super::ability_wording(rule).unwrap_or_else(|| "an ability".to_owned())
            )
        })
        .collect();
    let with = if quoted.is_empty() {
        String::new()
    } else {
        format!(" with {}", quoted.join(" and "))
    };
    let note = if note_name {
        format!("note the name of {what} and ")
    } else {
        String::new()
    };
    format!(
        "{note}put {what} onto the battlefield face down as a {power}/{toughness} creature{with}"
    )
}

/// A move of objects between zones.
fn moved(ctx: &Ctx, what: &Ref, to: &Destination) -> String {
    let what = phrase::who(ctx, what);
    match to {
        Destination::Hand => format!("return {what} to its owner's hand"),
        Destination::Graveyard => format!("put {what} into its owner's graveyard"),
        Destination::Command => format!("put {what} into its owner's command zone"),
        Destination::Battlefield {
            tapped,
            under,
            transformed,
            counters,
        } => {
            let with: Vec<String> = counters
                .iter()
                .map(|(kind, count)| format!("{count} {} counter", phrase::counter_text(kind)))
                .collect();
            let with = if with.is_empty() {
                String::new()
            } else {
                format!(" with {}", with.join(", "))
            };
            format!(
                "put {what} onto the battlefield{}{with}",
                entering(ctx, *tapped, under.as_ref(), *transformed)
            )
        }
        Destination::Library { place, order } => {
            let place = match place {
                Place::Top => "on top of".to_owned(),
                Place::Bottom => "on the bottom of".to_owned(),
                Place::Below(below) => format!("beneath the top {below} cards of"),
                Place::Shuffled => "into".to_owned(),
            };
            let order = match order {
                Some(Order::Random) => " in a random order",
                Some(Order::Chosen) => " in any order",
                None => "",
            };
            format!("put {what} {place} its owner's library{order}")
        }
        Destination::R6008FaceDownAs {
            power,
            toughness,
            rules,
            note_name,
        } => r6008_face_down_as(&what, (*power, *toughness), rules, *note_name),
        Destination::BattlefieldFaceDown { under } => format!(
            "put {what} onto the battlefield face down{}",
            entering(ctx, false, under.as_ref(), false)
        ),
        Destination::BattlefieldAttached {
            to,
            transformed,
            under,
            or_stays,
        } => {
            format!(
                "put {what} onto the battlefield{} attached to {}{}",
                entering(ctx, false, under.as_ref(), *transformed),
                phrase::who(ctx, to),
                if *or_stays {
                    "; what cannot be attached to it stays where it is"
                } else {
                    ""
                }
            )
        }
        Destination::R122BattlefieldNoted { .. } => format!(
            "return {what} to the battlefield under its owner's control tapped with the noted number and kind of counters on it"
        ),
        Destination::BattlefieldEnchanting { only } => format!(
            "put {what} onto the battlefield; an Aura may enchant only {} this way",
            phrase::selectors(ctx, only)
        ),
        Destination::R6502BattlefieldAs { .. } => r6502_moved(ctx, &what, to),
    }
}

/// A move onto the battlefield as an object with changes from the moment it enters.
fn r6502_moved(ctx: &Ctx, what: &str, to: &Destination) -> String {
    let Destination::R6502BattlefieldAs {
        r110_counters,
        r122_typed_counters,
        becomes,
        under,
        tapped,
        face_down,
    } = to
    else {
        return String::new();
    };
    let mut with: Vec<String> = r110_counters
        .iter()
        .map(|(kind, count)| {
            format!(
                "{} {} counters",
                phrase::amount(ctx, count),
                phrase::counter_text(kind)
            )
        })
        .collect();
    with.extend(r122_typed_counters.iter().map(|(filter, kind, count)| {
        format!(
            "{} {} counters if it's {}",
            phrase::amount(ctx, count),
            phrase::counter_text(kind),
            phrase::selectors(ctx, filter)
        )
    }));
    let with = if with.is_empty() {
        String::new()
    } else {
        format!(" with {}", with.join(", "))
    };
    let under = under.as_ref().map_or_else(String::new, |who| {
        format!(" under the control of {}", phrase::who(ctx, who))
    });
    let tapped = if *tapped { " tapped" } else { "" };
    let down = if *face_down { " face down" } else { "" };
    if becomes.is_empty() {
        format!("put {what} onto the battlefield{down}{tapped}{under}{with}")
    } else {
        format!(
            "put {what} onto the battlefield{down}{tapped}{under}{with}, as it enters and while it stays:"
        )
    }
}

/// The effects on permanents, spells and the cards they move.
fn permanents(ctx: &Ctx, effect: &Effect) -> Option<String> {
    Some(match effect {
        Effect::Move { what, to, .. } => moved(ctx, what, to),
        Effect::Destroy {
            what, regenerate, ..
        } => format!(
            "destroy {}{}",
            phrase::who(ctx, what),
            if *regenerate {
                ""
            } else {
                " (it can't be regenerated)"
            }
        ),
        Effect::Exile { what, duration, .. } => format!(
            "exile {}{}",
            phrase::who(ctx, what),
            duration
                .as_ref()
                .map_or_else(String::new, |until| format!(" {}", phrase::duration(until)))
        ),
        Effect::Sacrifice {
            who, filter, count, ..
        } => act(ctx, who, "sacrifice", &sacrificed(ctx, count, filter)),
        Effect::Counter { what, .. } => format!("counter {}", phrase::who(ctx, what)),
        Effect::Tap { what, .. } => format!("tap {}", phrase::who(ctx, what)),
        Effect::Untap { what } => format!("untap {}", phrase::who(ctx, what)),
        Effect::Attach { what, to, .. } => format!(
            "attach {} to {}",
            phrase::who(ctx, what),
            phrase::who(ctx, to)
        ),
        Effect::Transform { what } => format!("transform {}", phrase::who(ctx, what)),
        Effect::Fight { what, with, .. } => format!(
            "{} fights {}",
            phrase::who(ctx, what),
            phrase::who(ctx, with)
        ),
        Effect::Goad { what } => format!("goad {}", phrase::who(ctx, what)),
        Effect::EndGoad { what } => format!("end the goading of {}", phrase::who(ctx, what)),
        Effect::Regenerate { what, then } if then.is_empty() => {
            format!("regenerate {}", phrase::who(ctx, what))
        }
        Effect::R116Assimilate { what } => format!("assimilate {}", phrase::who(ctx, what)),
        Effect::Reattack {
            what,
            r109_to: Some(to),
            ..
        } => format!(
            "{} are now attacking {}",
            phrase::who(ctx, what),
            phrase::who(ctx, to)
        ),
        Effect::Reattack { what, players, .. } => format!(
            "you may reselect which {} {} is attacking",
            if *players {
                "player"
            } else {
                "player or permanent"
            },
            phrase::who(ctx, what)
        ),
        Effect::StillResolves => "it still resolves if its targets become illegal".to_owned(),
        Effect::Rephase => {
            "simultaneously, all phased-out creatures phase in and all creatures with phasing phase out".to_owned()
        }
        Effect::Explore { what } => format!("{} explores", phrase::who(ctx, what)),
        _ => return None,
    })
}

/// "a" for one, otherwise the amount.
fn bounds_of_count(ctx: &Ctx, count: &Amount) -> String {
    match count {
        Amount::Fixed(1) => "a".to_owned(),
        other => phrase::amount(ctx, other),
    }
}

/// The effects on counters, tokens and mana.
#[allow(clippy::too_many_lines)] // one arm for every shape
fn counters(ctx: &Ctx, effect: &Effect) -> Option<String> {
    Some(match effect {
        Effect::PutCounters {
            on,
            counter,
            count,
            by,
        } => format!(
            "{}put {} on {}",
            by.as_ref()
                .map_or_else(String::new, |by| format!("have {} ", phrase::who(ctx, by))),
            phrase::counted(
                ctx,
                count,
                &format!("{} counter", phrase::counter_text(counter))
            ),
            phrase::who(ctx, on)
        ),
        Effect::RemoveCounters {
            from,
            counter,
            count,
            up_to: false,
        } if *count == Amount::one() => format!(
            "remove a {} counter from {}",
            counter
                .as_ref()
                .map_or_else(String::new, phrase::counter_text),
            phrase::who(ctx, from)
        )
        .replace("a  counter", "a counter"),
        Effect::RemoveCounters {
            from,
            counter,
            count,
            up_to,
        } => format!(
            "remove {}{} {} counters from {}",
            if *up_to { "up to " } else { "" },
            phrase::amount(ctx, count),
            counter
                .as_ref()
                .map_or_else(|| "any".to_owned(), phrase::counter_text),
            phrase::who(ctx, from)
        ),
        Effect::MoveCounters {
            from,
            to,
            counter,
            count,
            up_to: _,
        } => format!(
            "move {} {} counters from {} to {}",
            phrase::amount(ctx, count),
            counter
                .as_ref()
                .map_or_else(|| "any".to_owned(), phrase::counter_text),
            phrase::who(ctx, from),
            phrase::who(ctx, to)
        ),
        Effect::AddMana {
            who,
            mana,
            times,
            only,
            lasts,
            when_spent,
        } => {
            let times = if *times == Amount::one() {
                String::new()
            } else {
                format!(", {} times", phrase::amount(ctx, times))
            };
            act(
                ctx,
                who,
                "add",
                &format!(
                    "{}{times}{}",
                    parts::mana(ctx, mana),
                    parts::mana_terms(ctx, only, *lasts, when_spent.as_deref())
                ),
            )
        }
        Effect::CreateToken {
            who,
            token,
            count,
            tapped,
            attacking,
            ..
        } => {
            let how = format!(
                "{}{}",
                if *tapped { ", tapped" } else { "" },
                if *attacking { ", attacking" } else { "" }
            );
            act(
                ctx,
                who,
                "create",
                &format!("{}: {}{how}", tokens(ctx, count), token_text(ctx, token)),
            )
        }
        Effect::R6602CreateAttached { who, token, to, .. } => act(
            ctx,
            who,
            "create",
            &format!(
                "{} attached to {}",
                token_text(ctx, token),
                phrase::who(ctx, to)
            ),
        ),
        _ => return None,
    })
}

/// The effects of the game itself: turns, the game's end, and other players' status.
fn game(ctx: &Ctx, effect: &Effect) -> Option<String> {
    Some(match effect {
        Effect::WinGame { who } => act(ctx, who, "win", "the game"),
        Effect::ExtraTurn { who, count, .. } => act(
            ctx,
            who,
            "take",
            &format!("{} extra", phrase::counted(ctx, count, "turn")),
        ),
        Effect::BecomeMonarch { who } => act(ctx, who, "become", "the monarch"),
        Effect::Revive { who, life, draw } => {
            let cards = if draw.is_zero() {
                String::new()
            } else {
                format!(" and draw {}", phrase::counted(ctx, draw, "card"))
            };
            let back = format!("to life with {} life", phrase::amount(ctx, life));
            format!("{}{cards}", act(ctx, who, "return", &back))
        }
        Effect::ReduceSpeed { who } => {
            act(ctx, who, "lose", "1 speed, keeping a speed of at least 1")
        }
        Effect::IncreaseSpeed { who } => act(ctx, who, "increase", "their speed by 1"),
        Effect::RestartGame { keep } => format!(
            "restart the game, leaving in exile each {}, then put those cards onto the battlefield under your control",
            phrase::selector(ctx, keep)
        ),
        Effect::ControlPlayer {
            who,
            by,
            extra_turn,
            while_resolving,
            land_mana,
        } => {
            let lands = if *land_mana {
                ", and that player activates only mana abilities of lands they control"
            } else {
                ""
            };
            let then = if *extra_turn {
                ", then that player takes an extra turn"
            } else {
                ""
            };
            let controls = if *by == Ref::You {
                "you control".to_owned()
            } else {
                format!("{} controls", phrase::who(ctx, by))
            };
            let who = phrase::who(ctx, who);
            match while_resolving {
                Some(spell) => format!(
                    "{controls} {who} while {} is resolving{lands}",
                    phrase::who(ctx, spell)
                ),
                None => format!("{controls} {who} during that player's next turn{then}"),
            }
        }
        Effect::Proliferate { who, .. } => act(ctx, who, "proliferate", ""),
        Effect::SeparatePiles {
            who,
            what,
            face_down,
            chooser,
            ..
        } => {
            let what = phrase::who(ctx, what);
            let down = match face_down {
                FaceDownPiles::None => "two piles",
                FaceDownPiles::One => "a face-down pile and a face-up pile",
                FaceDownPiles::Both => "two face-down piles",
            };
            format!(
                "{}, then {}",
                act(ctx, who, "separate", &format!("{what} into {down}")),
                act(ctx, chooser, "choose", "one of them")
            )
        }
        Effect::Rule { rule, duration } => {
            format!("{} {}", parts::rule(ctx, rule), phrase::duration(duration))
        }
        _ => return None,
    })
}

/// A token as its characteristics: "4/4 white Angel creature, flying".
fn token_text(ctx: &Ctx, token: &TokenRef) -> String {
    match token {
        TokenRef::Named(name) => name.clone(),
        TokenRef::Card(name) => format!("a copy of the card {name}"),
        TokenRef::Custom(spec) => spec_text(ctx, spec),
        TokenRef::Sized {
            size,
            toughness,
            token,
        } => {
            let power = phrase::amount(ctx, size);
            let toughness = toughness
                .as_ref()
                .map_or_else(|| power.clone(), |t| phrase::amount(ctx, t));
            format!("{power}/{toughness} {}", spec_text(ctx, token))
        }
        TokenRef::R4700OfChosen { size } => {
            let size = phrase::amount(ctx, size);
            format!("{size}/{size} creature of the chosen color and type")
        }
        TokenRef::CopyOf {
            of,
            except,
            no_mana_cost,
        } => {
            let mut text = format!("a copy of {}", phrase::who(ctx, of));
            if *no_mana_cost {
                text.push_str(" with no mana cost");
            }
            // The exceptions are part of what the copy is (CR 707.9b): "except it has base power 2".
            if !except.is_empty() {
                let changes: Vec<String> = except
                    .iter()
                    .map(|change| parts::modification(ctx, change))
                    .collect();
                let _ = write!(text, ", except it {}", changes.join(" and "));
            }
            text
        }
        TokenRef::EntersWith {
            token,
            counter,
            count,
        } => format!(
            "{} that enters with {} {} counters",
            token_text(ctx, token),
            phrase::amount(ctx, count),
            phrase::counter_text(counter)
        ),
        TokenRef::P158WithTriggersOf { token, of } => format!(
            "{} with all triggered abilities of {}",
            spec_text(ctx, token),
            of.iter()
                .map(|named| phrase::who(ctx, named))
                .collect::<Vec<_>>()
                .join(" and ")
        ),
    }
}

/// The characteristics of a token and its keywords.
fn spec_text(ctx: &Ctx, spec: &TokenSpec) -> String {
    let mut words = Vec::new();
    if let (Some(power), Some(toughness)) = (spec.power, spec.toughness) {
        words.push(format!("{power}/{toughness}"));
    }
    words.extend(
        spec.supertypes
            .iter()
            .map(|kind| generic::words(&format!("{kind:?}"))),
    );
    words.extend(
        spec.colors
            .iter()
            .map(|color| generic::words(&format!("{color:?}"))),
    );
    words.extend(spec.subtypes.iter().map(|kind| kind.0.clone()));
    words.extend(
        spec.types
            .iter()
            .map(|kind| generic::words(&format!("{kind:?}"))),
    );
    // A token without a name of its own is called by its subtypes (CR 111.4).
    let kinds: Vec<&str> = spec.subtypes.iter().map(|kind| kind.0.as_str()).collect();
    if spec.name != kinds.join(" ") {
        words.push(format!("named {}", spec.name));
    }
    if let Some(cost) = &spec.mana_cost {
        words.push(format!("with mana cost {cost}"));
    }
    let keywords: Vec<String> = spec
        .abilities
        .iter()
        .map(|ability| match ability {
            crate::ability::Ability::Keyword(keyword) => parts::keyword(ctx, keyword),
            // The words of the ability itself, so a reader can check them ("[−1]: Surveil 1" of a Jace token).
            other => format!(
                "“{}”",
                steps::ability(other)
                    .iter()
                    .map(|step| step.text.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        })
        .collect();
    let abilities = if keywords.is_empty() {
        String::new()
    } else {
        format!(", {}", keywords.join(", "))
    };
    format!("{}{abilities}", words.join(" "))
}

/// A mode of a modal ability: its label, then its targets and effects.
fn mode(ctx: &Ctx, number: usize, mode: &Mode, depth: u8, out: &mut Vec<Step>) {
    let inner = ctx.with_targets(&mode.targets);
    let label = mode.label.as_ref().map_or_else(
        || format!("mode {number}:"),
        |label| format!("mode {number}, \u{201c}{label}\u{201d}:"),
    );
    out.push(Step::new(depth, label));
    steps::targets(&inner, depth + 1, out);
    list(&inner, &mode.effects, depth + 1, out);
}

/// How often a cost may be paid: "any number of times", "up to 3 times".
fn at_most(most: Option<u32>) -> String {
    most.map_or_else(
        || "any number of times".to_owned(),
        |most| format!("up to {most} times"),
    )
}

/// The effects that hold other effects: a block of steps under a line that says when or for whom they run.
#[allow(clippy::too_many_lines)] // one arm for every shape
fn block(ctx: &Ctx, effect: &Effect, depth: u8, out: &mut Vec<Step>) -> bool {
    match effect {
        Effect::Move {
            what,
            to: to @ Destination::R6502BattlefieldAs { becomes, .. },
            ..
        } => {
            out.push(Step::new(depth, moved(ctx, what, to)));
            parts::modifications(ctx, becomes, depth + 1, out);
        }
        Effect::If {
            condition,
            then,
            otherwise,
        } => {
            out.push(Step::new(
                depth,
                format!("if {}:", phrase::condition(ctx, condition)),
            ));
            list(ctx, then, depth + 1, out);
            if !otherwise.is_empty() {
                out.push(Step::new(depth, "otherwise:"));
                list(ctx, otherwise, depth + 1, out);
            }
        }
        Effect::Together { effects } => {
            out.push(Step::new(depth, "at the same time:"));
            list(ctx, effects, depth + 1, out);
        }
        Effect::May { who, effects, .. } => {
            out.push(Step::new(depth, format!("{} may:", phrase::who(ctx, who))));
            list(ctx, effects, depth + 1, out);
        }
        Effect::PayAnyTimes {
            who, cost, most, ..
        } => {
            let paid = may_pay(ctx, who, &parts::cost(ctx, cost));
            out.push(Step::new(depth, format!("{paid} {}", at_most(*most))));
        }
        Effect::Pay {
            who,
            cost,
            times,
            paid,
            unpaid,
        } => {
            let times = if *times == Amount::one() {
                String::new()
            } else {
                format!(" {} times", phrase::amount(ctx, times))
            };
            out.push(Step::new(
                depth,
                format!("{}{times}:", may_pay(ctx, who, &parts::cost(ctx, cost))),
            ));
            if !paid.is_empty() {
                out.push(Step::new(depth + 1, "if paid:"));
                list(ctx, paid, depth + 2, out);
            }
            if !unpaid.is_empty() {
                out.push(Step::new(depth + 1, "if not paid:"));
                list(ctx, unpaid, depth + 2, out);
            }
        }
        Effect::Modal {
            who,
            choose,
            repeat,
            at_random,
            different_players,
            none_or_most,
            once_each_turn,
            once_ever,
            all_if,
            mode_costs,
            extra_mode_cost,
            pawprints,
            modes,
        } => {
            let how = bounds(ctx, choose);
            let how = if how == "a" { "one".to_owned() } else { how };
            let mut again = String::new();
            for (holds, words) in [
                (*repeat, ", a mode may repeat"),
                (*at_random, ", at random"),
                (*none_or_most, ", none or the most"),
                (*different_players, ", each targets a different player"),
                (*once_each_turn, ", none chosen before this turn"),
                (*once_ever, ", none chosen before"),
            ] {
                if holds {
                    again += words;
                }
            }
            if let Some(cost) = extra_mode_cost {
                let _ = write!(
                    again,
                    ", {} more for each mode beyond the first",
                    parts::cost(ctx, cost)
                );
            }
            if let Some(all) = all_if {
                let _ = write!(again, ", or any number if {}", phrase::condition(ctx, all));
            }
            if *who != Ref::You {
                let _ = write!(again, ", chosen by {}", phrase::who(ctx, who));
            }
            out.push(Step::new(
                depth,
                format!(
                    "choose {how} mode{}{again}:",
                    if how == "one" { "" } else { "s" }
                ),
            ));
            for (at, each) in modes.iter().enumerate() {
                if let Some(cost) = mode_costs.get(at).filter(|cost| !cost.0.is_empty()) {
                    let cost = format!("for {} more:", parts::cost(ctx, cost));
                    out.push(Step::new(depth + 1, cost));
                }
                if let Some(prints) = pawprints.get(at) {
                    out.push(Step::new(depth + 1, format!("counts as {prints} {{P}}:")));
                }
                mode(ctx, at + 1, each, depth + 1, out);
            }
        }
        Effect::Either { first, second } => {
            out.push(Step::new(depth, "you choose one as this resolves:"));
            list(ctx, first, depth + 1, out);
            out.push(Step::new(depth + 1, "or:"));
            list(ctx, second, depth + 1, out);
        }
        Effect::OneOf { who, options } => {
            let chooses = phrase::verb(ctx, who, "choose", "one as this resolves:");
            out.push(Step::new(depth, chooses));
            for (at, option) in options.iter().enumerate() {
                if at > 0 {
                    out.push(Step::new(depth + 1, "or:"));
                }
                list(ctx, option, depth + 1, out);
            }
        }
        _ => return repeated(ctx, effect, depth, out),
    }
    true
}

/// The blocks that repeat, delay or last: for each, a later trigger, a continuous effect.
#[allow(clippy::too_many_lines)] // one arm for every shape
fn repeated(ctx: &Ctx, effect: &Effect, depth: u8, out: &mut Vec<Step>) -> bool {
    match effect {
        Effect::RepeatEach { over, effects, .. } => {
            out.push(Step::new(
                depth,
                format!(
                    "for each {}{}{}:",
                    if matches!(over, Ref::Bound(_)) {
                        "of "
                    } else {
                        ""
                    },
                    phrase::who(ctx, over).trim_start_matches("each "),
                    crate::at_once::passes_words(effect)
                ),
            ));
            list(ctx, effects, depth + 1, out);
        }
        Effect::RepeatWhile {
            condition,
            effects,
            most,
            times,
            at_least_once,
            ask,
        } => {
            // A condition that always holds ("0 is 0") bounds nothing: the repeat is "X times".
            let always = matches!(
                condition,
                Condition::Compare { left, op: Cmp::Eq, right } if left == right
            );
            // The engine's own bound on every repeat is no limit the card sets ("as many times as you choose").
            let mut head = match times {
                Some(times) => format!("repeat {} times", phrase::amount(ctx, times)),
                None if *most >= MOST_PASSES => "repeat".to_owned(),
                None => format!("repeat at most {most} times"),
            };
            if !always {
                let _ = write!(head, " while {}", phrase::condition(ctx, condition));
            }
            if *at_least_once {
                head += ", at least once";
            }
            if let Some(who) = ask {
                let _ = write!(
                    head,
                    ", each time {}",
                    phrase::verb(ctx, who, "choose", "to")
                );
            }
            out.push(Step::new(depth, format!("{head}:")));
            list(ctx, effects, depth + 1, out);
        }
        Effect::Regenerate { what, then } => {
            out.push(Step::new(
                depth,
                format!(
                    "regenerate {}, and when it regenerates this way:",
                    phrase::who(ctx, what)
                ),
            ));
            list(ctx, then, depth + 1, out);
        }
        Effect::DelayedTrigger {
            intervening_if: None,
            when,
            effects,
            once,
            this_turn,
            later_turn,
            until,
            targets,
            unless_paid,
        } => {
            let scope = match until {
                Some(until) => format!(" {}", phrase::duration(until)),
                None if *this_turn => " this turn".to_owned(),
                None if *later_turn => " in a later turn".to_owned(),
                None => String::new(),
            };
            let times = if *once { "the next time" } else { "each time" };
            let paid = unless_paid.as_ref().map_or_else(String::new, |price| {
                format!(
                    " unless {} paid {} before",
                    phrase::who(ctx, &price.who),
                    price.cost
                )
            });
            out.push(Step::new(
                depth,
                format!("{times}{scope}, {}{paid}:", parts::trigger(ctx, when)),
            ));
            // What sets it off is its own event, not that of the ability around it.
            let own = ctx.set_off_by(when);
            if targets.is_empty() {
                list(&own, effects, depth + 1, out);
            } else {
                // A delayed trigger with targets of its own names them in its effects.
                let inner = own.with_targets(targets);
                steps::targets(&inner, depth + 1, out);
                list(&inner, effects, depth + 1, out);
            }
        }
        Effect::Shield { when, by, duration } => {
            out.push(Step::new(
                depth,
                format!(
                    "{}, if {}:",
                    phrase::duration(duration),
                    parts::replace_when(ctx, when)
                ),
            ));
            parts::replace_by(ctx, by, depth + 1, out);
        }
        Effect::Continuous {
            affected,
            mods,
            duration,
        } => {
            out.push(Step::new(
                depth,
                format!(
                    "{}, {}:",
                    phrase::who(ctx, affected),
                    phrase::duration(duration)
                ),
            ));
            parts::modifications(ctx, mods, depth + 1, out);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    //! Goal: the common effects read as one English line each, the effects that hold others as an indented block, and an effect no arm words still shows its variant and fields.
    use rstest::rstest;

    use super::*;

    fn lines(json: &str) -> Vec<String> {
        let effect: Effect = serde_json::from_str(json).unwrap();
        let mut out = Vec::new();
        push(&Ctx::none(), &effect, 0, &mut out);
        out.iter()
            .map(|step| format!("{}{}", "  ".repeat(usize::from(step.depth)), step.text))
            .collect()
    }

    #[rstest]
    #[case::draw(r#"{"Draw":{}}"#, "draw a card")]
    #[case::restart_game(
        r#"{"RestartGame":{"keep":[{"ExiledWith":"This"}]}}"#,
        "restart the game, leaving in exile each permanent exiled with this permanent, then put those cards onto the battlefield under your control"
    )]
    #[case::control_player(
        r#"{"ControlPlayer":{"who":"Opponents","extra_turn":true}}"#,
        "you control each opponent during that player's next turn, then that player takes an extra turn"
    )]
    #[case::draw_two_for_them(
        r#"{"Draw":{"who":"Opponents","count":2}}"#,
        "each opponent draws 2 cards"
    )]
    #[case::damage(
        r#"{"DealDamage":{"to":"This","amount":3}}"#,
        "deal 3 damage to this permanent"
    )]
    #[case::life(r#"{"GainLife":{"amount":"X"}}"#, "gain X life")]
    #[case::destroy(
        r#"{"Destroy":{"what":"This","regenerate":false}}"#,
        "destroy this permanent (it can't be regenerated)"
    )]
    #[case::scry(r#"{"Scry":{"count":2}}"#, "scry 2")]
    #[case::mana(r#"{"AddMana":{"mana":{"Fixed":["Red","Red"]}}}"#, "add {R}{R}")]
    #[case::token(
        r#"{"CreateToken":{"token":{"Custom":{"name":"Angel","colors":["White"],"types":["Creature"],"subtypes":["Angel"],"power":4,"toughness":4,"abilities":[{"Keyword":"Flying"}]}}}}"#,
        "create 1 token: 4/4 white Angel creature, flying"
    )]
    #[case::counters(
        r#"{"PutCounters":{"on":"This","counter":"+1/+1","count":2}}"#,
        "put 2 +1/+1 counters on this permanent"
    )]
    #[case::counted_by_what_it_counts(
        r#"{"Draw":{"count":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}"#,
        "draw cards equal to the number of creatures you control"
    )]
    #[case::sacrifice_itself(r#"{"Sacrifice":{"filter":["This"]}}"#, "sacrifice this permanent")]
    #[case::tokens_by_x(
        r#"{"CreateToken":{"token":{"Named":"Treasure"},"count":"X"}}"#,
        "create X tokens: Treasure"
    )]
    #[case::search_a_card(
        r#"{"Search":{"filter":[{"Type":"Creature"}],"as":"found","reveal":true}}"#,
        "search your library for a creature card and reveal it"
    )]
    #[case::search_cards(
        r#"{"Search":{"filter":[{"Type":"Land"},{"Supertype":"Basic"}],"count":{"min":0,"max":2},"as":"found"}}"#,
        "search your library for up to 2 basic land cards"
    )]
    #[case::unworded(
        r#"{"Venture":{"who":"You","undercity":true}}"#,
        "venture into Undercity"
    )]
    fn an_effect_is_one_line(#[case] json: &str, #[case] shown: &str) {
        assert_eq!(lines(json), vec![shown.to_owned()]);
    }

    #[test]
    fn a_condition_and_its_effects_are_a_block() {
        let shown = lines(
            r#"{"If":{"condition":{"Compare":{"left":{"Life":"You"},"op":"Ge","right":40}},"then":[{"Draw":{}}],"otherwise":[{"Scry":{"count":1}}]}}"#,
        );
        assert_eq!(
            shown,
            [
                "if your life total is at least 40:",
                "  draw a card",
                "otherwise:",
                "  scry 1"
            ]
        );
    }

    #[test]
    fn a_modal_ability_lists_its_modes() {
        let shown = lines(
            r#"{"Modal":{"choose":{"min":1,"max":1},"modes":[{"label":"Disarm","effects":[{"Draw":{}}]},{"effects":[{"Scry":{"count":1}}]}]}}"#,
        );
        assert_eq!(shown[0], "choose one mode:");
    }
}
