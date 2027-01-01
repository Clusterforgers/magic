//! Casting during a resolution: "Discover 4.", and the sentences of an exile from the top of a library until a card is
//! found, the free cast of it and the move of the cards exiled to the bottom, each read from its wording and written
//! back the same way; and the impulse draw, "Exile the top card of your library. You may play that card this turn."

use mtg_core::card::CardType;

use super::amounts::{points, points_text};
use super::library::{top_cards, top_text};
use super::tokens::Reader;
use crate::effect::{Destination, EXILED, Effect, FOUND, IMPULSE, Order, Place, discover, impulse};
use crate::modify::Duration;
use crate::refs::{Bounds, Pred, Ref, Selector, ZoneKind};
use crate::value::{Amount, Cmp, StatKind};

/// "Discover 4.": the exiling until a nonland card of that value or less, the cast for nothing or the move to the
/// hand, and the move of the cards exiled to the bottom (CR 701.57a).
pub fn discover_sentence(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    r.need("discover")?;
    Some(discover(points(r)?))
}

/// "Exile cards from the top of your library until you exile a nonland card with mana value 3 or less."
pub fn exile_until(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    r.need(
        "exile cards from the top of your library until you exile a nonland card with mana value",
    )?;
    let count = points(r)?;
    r.need("or less")?;
    Some(vec![Effect::ExileUntil {
        who: Ref::You,
        filter: nonland_up_to(count),
        total: None,
        r120_count: None,
        bind: FOUND.to_owned(),
        exiled_as: EXILED.to_owned(),
    }])
}

/// "Exile the top card of your library.", "Exile the top two cards of your library.": the cards are exiled face up and
/// named for the sentence that lets the player play them.
pub fn exile_top(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    r.need("exile")?;
    let count = top_cards(r)?;
    let count = super::library::r117_top_of(r, "of your library", count)?;
    Some(vec![Effect::ExileTop {
        who: Ref::You,
        count,
        bind: IMPULSE.to_owned(),
        sealed: false,
        bottom: false,
        r406_held_by: None,
    }])
}

/// "You may play that card this turn.", "Until end of turn, you may play that card.", "Until the end of your next turn,
/// you may play those cards.", "You may play that card for as long as you control ~.", "You may play that card until your
/// next end step.", "You may play up to two of those cards until the end of your next turn.": the permission to play the
/// cards an exile from the top of a library named, and the most of them it lets be played.
fn may_play(r: &mut Reader<'_>, count: &Amount) -> Option<(Duration, Option<u32>)> {
    let leading = r.attempt(|r| {
        let duration = if r.words("until end of turn") {
            Duration::UntilEndOfTurn
        } else if r.words("until end of combat on your next turn") {
            Duration::UntilEndOfCombatOnYourNextTurn
        } else if r.words("until your next end step") {
            Duration::UntilYourNextEndStep
        } else {
            r.need("until the end of your next turn")?;
            Duration::UntilEndOfYourNextTurn
        };
        r.punct(',').then_some(duration)
    });
    r.need("you may play")?;
    let mut limit = None;
    if count.is_one() {
        r.need("that card")?;
    } else if r.words("up to") {
        // "You may play up to two of those cards": at most that many of them, all told.
        limit = Some(super::facts::quantity(r).filter(|most| *most > 1)?);
        r.need("of those cards")?;
    } else if !(r.words("those cards") || r.word("them")) {
        return None;
    }
    let duration = match leading {
        Some(duration) => Some(duration),
        None if r.words("for as long as you control") => {
            r.source().then_some(Duration::WhileYouControlSource)
        }
        None if r.words("until your next end step") => Some(Duration::UntilYourNextEndStep),
        None if limit.is_some() && r.words("until the end of your next turn") => {
            Some(Duration::UntilEndOfYourNextTurn)
        }
        None => r.need("this turn").map(|()| Duration::UntilEndOfTurn),
    }?;
    Some((duration, limit))
}

/// Sets the most cards the permission of an impulse draw lets be played, all told.
fn p158_limited(mut permission: Effect, most: Option<u32>) -> Effect {
    if let Effect::Rule {
        rule: crate::modify::GameRule::MayCast(cast),
        ..
    } = &mut permission
    {
        cast.limit = most;
    }
    permission
}

/// The sentences that follow an exiling until a card is found and refer to what it exiled: "You may cast it without paying
/// its mana cost." and "Put all cards exiled this way that weren't cast on the bottom of your library in a random order."
pub fn after_exiling(r: &mut Reader<'_>, effects: &mut Vec<Effect>) -> Option<()> {
    let last = effects.last()?;
    let next = match last {
        Effect::ExileUntil { bind, .. } if bind == FOUND => {
            r.need("you may cast")?;
            (r.word("it") || r.words("that card")).then_some(())?;
            r.need("without paying its mana cost")?;
            Effect::CastFromZone {
                at_most: None,
                spell: None,
                rather: None,
                additional: None,
                spend_as: crate::modify::SpendAs::default(),
                who: Ref::You,
                what: Ref::Bound(FOUND.to_owned()),
                free: true,
                play: false,
                way: None,
                transformed: false,
                bind: None,
                otherwise: Vec::new(),
                must: false,
            }
        }
        Effect::ExileTop { count, bind, .. } if bind == IMPULSE => {
            let (duration, most) = may_play(r, count)?;
            p158_limited(impulse(count.clone(), duration).remove(1), most)
        }
        Effect::CastFromZone { .. } => {
            r.need("put all cards exiled this way that weren't cast on the bottom of your library in a random order")?;
            bottom_in_a_random_order()
        }
        _ => return None,
    };
    r.sentence_end().then(|| effects.push(next))
}

/// "a nonland card with mana value N or less".
fn nonland_up_to(count: Amount) -> Selector {
    Selector(vec![
        Pred::Not(Box::new(Pred::Type(CardType::Land))),
        Pred::Compare {
            stat: StatKind::ManaValue,
            op: Cmp::Le,
            to: count,
        },
    ])
}

/// The cards exiled that are still in exile go to the bottom of the library in a random order.
fn bottom_in_a_random_order() -> Effect {
    Effect::Move {
        what: Ref::Bound(EXILED.to_owned()),
        to: Destination::Library {
            place: Place::Bottom,
            order: Some(Order::Random),
        },
        bind: None,
    }
}

/// The sentence the effects at the front of the list are when they are discover, and how many effects it takes.
pub fn discover_text(effects: &[Effect]) -> Option<(String, usize)> {
    let [
        Effect::ExileUntil {
            filter: Selector(preds),
            total: None,
            ..
        },
        ..,
    ] = effects
    else {
        return None;
    };
    let [
        _,
        Pred::Compare {
            op: Cmp::Le,
            to: count,
            ..
        },
    ] = preds.as_slice()
    else {
        return None;
    };
    let text = format!("discover {}", points_text(count)?);
    let steps = discover(count.clone());
    (effects.get(..steps.len())? == steps.as_slice()).then_some((text, steps.len()))
}

/// The two sentences the effects at the front of the list are when they are an impulse draw, and how many effects they take.
pub fn impulse_text(effects: &[Effect]) -> Option<(String, usize)> {
    let [
        Effect::ExileTop { count, bind, .. },
        Effect::Rule { duration, .. },
        ..,
    ] = effects
    else {
        return None;
    };
    let most = match &effects[1] {
        Effect::Rule {
            rule: crate::modify::GameRule::MayCast(cast),
            ..
        } => cast.limit,
        _ => None,
    };
    // The name the cards are bound to is the translator's choice; the permission must name the same one.
    let mut named = impulse_named(count, duration, bind);
    if let Some(permission) = named.pop() {
        named.push(p158_limited(permission, most));
    }
    if effects.get(..2)? != named {
        return None;
    }
    if let Some(most) = most {
        // "You may play up to two of those cards until the end of your next turn."
        let most = super::amounts::count_word(most).filter(|_| most > 1 && !count.is_one())?;
        let may = match duration {
            Duration::UntilEndOfTurn => {
                format!("You may play up to {most} of those cards this turn")
            }
            Duration::UntilEndOfYourNextTurn => {
                format!("You may play up to {most} of those cards until the end of your next turn")
            }
            _ => return None,
        };
        return Some((
            format!("exile {} of your library. {may}", top_text(count)?),
            2,
        ));
    }
    let cards = if count.is_one() {
        "that card"
    } else {
        "those cards"
    };
    let may = match duration {
        Duration::UntilEndOfTurn => format!("You may play {cards} this turn"),
        Duration::UntilEndOfYourNextTurn => {
            format!("Until the end of your next turn, you may play {cards}")
        }
        Duration::UntilEndOfCombatOnYourNextTurn => {
            format!("Until end of combat on your next turn, you may play {cards}")
        }
        Duration::WhileYouControlSource => {
            format!("You may play {cards} for as long as you control ~")
        }
        Duration::UntilYourNextEndStep => format!("You may play {cards} until your next end step"),
        _ => return None,
    };
    Some((
        format!("exile {} of your library. {may}", top_text(count)?),
        2,
    ))
}

/// The impulse draw with the exiled cards bound to `bind` (r7d).
fn impulse_named(count: &Amount, duration: &Duration, bind: &str) -> Vec<Effect> {
    let mut effects = impulse(count.clone(), duration.clone());
    for effect in &mut effects {
        match effect {
            Effect::ExileTop { bind: named, .. } => bind.clone_into(named),
            Effect::Rule {
                rule: crate::modify::GameRule::MayCast(permission),
                ..
            } => permission.only = Some(Ref::Bound(bind.to_owned())),
            _ => {}
        }
    }
    effects
}

/// The other wordings of an impulse draw in the text of an ability: the duration may come first and the cards may be
/// "them".
pub fn impulse_wordings(text: String) -> Vec<String> {
    let mut found = vec![text];
    for (from, to) in [
        (
            "You may play that card this turn",
            "Until end of turn, you may play that card",
        ),
        (
            "You may play those cards this turn",
            "Until end of turn, you may play those cards",
        ),
        // r7d: one card may be "it", and the duration may follow the permission.
        (
            "You may play that card this turn",
            "You may play it this turn",
        ),
        (
            "Until the end of your next turn, you may play that card",
            "You may play that card until the end of your next turn",
        ),
        (
            "You may play that card until the end of your next turn",
            "You may play it until the end of your next turn",
        ),
        (
            "Until the end of your next turn, you may play those cards",
            "You may play those cards until the end of your next turn",
        ),
        (
            "You may play that card until your next end step",
            "Until your next end step, you may play that card",
        ),
        (
            "You may play those cards until your next end step",
            "Until your next end step, you may play those cards",
        ),
        (
            "You may play that card until your next end step",
            "You may play it until your next end step",
        ),
        (
            "Until your next end step, you may play that card",
            "Until your next end step, you may play it",
        ),
        ("You may play those cards", "You may play them"),
        ("you may play those cards", "you may play them"),
    ] {
        let more: Vec<String> = found
            .iter()
            .filter(|text| text.contains(from))
            .map(|text| text.replace(from, to))
            .collect();
        found.extend(more);
    }
    found
}

/// The name the card chosen from those exiled with the source is bound to.
const PLAYED: &str = "played";

/// The cards exiled with the source: "the exiled card" of hideaway.
fn exiled_with_source() -> Ref {
    Ref::Each(Selector(vec![
        Pred::In(ZoneKind::Exile),
        Pred::ExiledWith(Ref::This),
    ]))
}

/// The player may play or cast the card at no cost, during the resolution.
fn free_cast(what: Ref, play: bool) -> Effect {
    Effect::CastFromZone {
        at_most: None,
        spell: None,
        rather: None,
        additional: None,
        spend_as: crate::modify::SpendAs::default(),
        who: Ref::You,
        what,
        free: true,
        play,
        way: None,
        transformed: false,
        bind: None,
        otherwise: Vec::new(),
        must: false,
    }
}

/// "You may play the exiled card without paying its mana cost.", "You may cast the exiled card without paying its mana
/// cost.", "You may play one of them without paying its mana cost.": the card exiled with the source, played (a land is
/// put onto the battlefield) or cast for no mana; with several cards the player first chooses one.
pub fn exiled_card(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    r.need("you may")?;
    let play = r.word("play");
    if !play {
        r.need("cast")?;
    }
    let effects = if r.words("the exiled card") {
        vec![free_cast(exiled_with_source(), play)]
    } else {
        r.need("one of them")?;
        vec![
            Effect::Choose {
                who: Ref::You,
                from: exiled_with_source(),
                count: Bounds::default(),
                bind: PLAYED.to_owned(),
                rest_as: None,
                differ: None,
            },
            free_cast(Ref::Bound(PLAYED.to_owned()), play),
        ]
    };
    r.need("without paying its mana cost")?;
    Some(effects)
}

/// The sentence the effects at the front of the list are when they are a discover, an impulse draw or the free cast of the
/// card exiled with the source, and how many effects it takes.
pub fn sentence_text(effects: &[Effect]) -> Option<(String, usize)> {
    discover_text(effects)
        .or_else(|| impulse_text(effects))
        .or_else(|| exiled_text(effects))
}

/// The sentence the effects at the front of the list are when they play or cast the card exiled with the source, and how
/// many effects it takes.
pub fn exiled_text(effects: &[Effect]) -> Option<(String, usize)> {
    if let [
        Effect::Choose {
            who: Ref::You,
            from,
            count,
            bind,
            rest_as: None,
            differ: None,
        },
        Effect::CastFromZone {
            what: Ref::Bound(played),
            play,
            ..
        },
        ..,
    ] = effects
        && *from == exiled_with_source()
        && count.is_one()
        && bind == PLAYED
        && played == PLAYED
        && effects.get(1) == Some(&free_cast(Ref::Bound(PLAYED.to_owned()), *play))
    {
        let verb = if *play { "play" } else { "cast" };
        return Some((
            format!("you may {verb} one of them without paying its mana cost"),
            2,
        ));
    }
    let [Effect::CastFromZone { play, .. }, ..] = effects else {
        return None;
    };
    (effects.first() == Some(&free_cast(exiled_with_source(), *play))).then(|| {
        let verb = if *play { "play" } else { "cast" };
        (
            format!("you may {verb} the exiled card without paying its mana cost"),
            1,
        )
    })
}

/// Whether the text is the wording `exiled_card` reads, after "you may".
pub fn is_exiled_card_text(text: &str) -> bool {
    ["play", "cast"].iter().any(|verb| {
        ["the exiled card", "one of them"]
            .iter()
            .any(|what| text == format!("{verb} {what} without paying its mana cost"))
    })
}

/// The wording of the effects of the sentences above, one effect each.
pub fn text(effect: &Effect) -> Option<String> {
    if let Some((text, 1)) = exiled_text(std::slice::from_ref(effect)) {
        return Some(text);
    }
    Some(match effect {
        // The name the cards are bound to is bookkeeping: the sentence is the same whatever a later step calls them.
        Effect::ExileTop {
            who: Ref::You,
            count,
            sealed,
            bottom: false,
            r406_held_by: None,
            ..
        } => {
            let face = if *sealed { " face down" } else { "" };
            format!("exile {} of your library{face}", top_text(count)?)
        }
        // The library of the player an event names: "exile the top card of that player's library".
        Effect::ExileTop {
            who: Ref::Triggering,
            count,
            sealed: false,
            bottom: false,
            r406_held_by: None,
            ..
        } => format!("exile {} of that player's library", top_text(count)?),
        Effect::ExileUntil {
            who: Ref::You,
            filter: Selector(preds),
            total: None,
            r120_count: None,
            bind,
            exiled_as,
        } if bind == FOUND && exiled_as == EXILED => {
            let [
                _,
                Pred::Compare {
                    op: Cmp::Le,
                    to: count,
                    ..
                },
            ] = preds.as_slice()
            else {
                return None;
            };
            format!(
                "exile cards from the top of your library until you exile a nonland card with mana value {} or less",
                points_text(count)?
            )
        }
        Effect::CastFromZone { at_most: None, spell: None, rather: None, additional: None, spend_as: crate::modify::SpendAs::Normal,
            who: Ref::You,
            what: Ref::Bound(name),
            free: true,
            play: false,
            way: None,
            transformed: false,
            bind: None,
            otherwise, must: false, } if name == FOUND && otherwise.is_empty() => {
            "you may cast it without paying its mana cost".to_owned()
        }
        moved if *moved == bottom_in_a_random_order() => {
            "put all cards exiled this way that weren't cast on the bottom of your library in a random order".to_owned()
        }
        _ => return None,
    })
}

/// The name the spell chosen to be cast for free from the hand is bound to.
pub const FROM_HAND: &str = "spell";

/// "You may cast a spell with mana value 4 or less from your hand without paying its mana cost.": the player chooses at
/// most one nonland card of their hand, and casts it for free.
pub fn free_cast_from_hand(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    r.need("you may cast a spell")?;
    let read_limit = |r: &mut Reader<'_>| {
        r.attempt(|r| {
            r.need("with mana value")?;
            let count = points(r)?;
            r.need("or less").map(|()| count)
        })
    };
    let mut limit = read_limit(r);
    r.need("from your hand")?;
    // "a spell from your hand with mana value 8 or less" (Marvo, Deep Operative) names the limit after the hand.
    if limit.is_none() {
        limit = read_limit(r);
    }
    r.need("without paying its mana cost")?;
    let mut from = vec![
        Pred::In(ZoneKind::Hand),
        Pred::OwnedBy(Ref::You),
        Pred::Not(Box::new(Pred::Type(CardType::Land))),
    ];
    from.extend(limit.map(|to| Pred::Compare {
        stat: StatKind::ManaValue,
        op: Cmp::Le,
        to,
    }));
    Some(vec![
        Effect::Choose {
            who: Ref::You,
            from: Ref::Each(Selector(from)),
            count: Bounds::up_to(Some(Amount::Fixed(1))),
            bind: FROM_HAND.to_owned(),
            rest_as: None,
            differ: None,
        },
        Effect::CastFromZone {
            at_most: None,
            spell: None,
            rather: None,
            additional: None,
            spend_as: crate::modify::SpendAs::default(),
            who: Ref::You,
            what: Ref::Bound(FROM_HAND.to_owned()),
            free: true,
            play: false,
            way: None,
            transformed: false,
            bind: None,
            otherwise: Vec::new(),
            must: false,
        },
    ])
}
