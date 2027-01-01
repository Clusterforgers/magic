//! "You may cast this card from your graveyard as long as you control a Zombie.", "... if you gained life this turn.",
//! "... by paying 3 life and discarding a card in addition to paying its other costs.": a card's permission to cast itself
//! from its owner's graveyard, a rule that works from there.

use super::tokens::Reader;
use crate::ability::Ability;
use crate::cost::Cost;
use crate::modify::{CastPermission, GameRule};
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::Condition;

/// "You may cast this card from your graveyard or from exile[ by paying C in addition to paying its other costs][ as long as C| if C]".
pub fn c8_eg_cast_itself(r: &mut Reader<'_>) -> Option<Ability> {
    r.need("you may cast")?;
    r.source().then_some(())?;
    let zone = if r.words("from exile") {
        ZoneKind::Exile
    } else {
        r.need("from your graveyard")?;
        ZoneKind::Graveyard
    };
    let additional = if r.word("by") {
        Some(super::dk1d_by_paying::read(r)?)
    } else {
        None
    };
    let condition = if r.peek_word() == Some("as") {
        Some(super::as_long_as::read(r, None)?)
    } else if r.word("if") {
        Some(super::conditional::if_condition(r)?)
    } else {
        None
    };
    Some(Ability::Rule {
        rule: GameRule::MayCast(c8_eg_permission(additional, zone)),
        condition,
        from: zone,
    })
}

/// The permission the reader gives: the card itself, cast by its owner from the graveyard, for the costs added.
fn c8_eg_permission(additional: Option<Cost>, zone: ZoneKind) -> CastPermission {
    CastPermission {
        rather: None,
        who: Ref::You,
        what: Selector(vec![Pred::This]),
        from: Some(zone),
        free: false,
        flash: false,
        only: None,
        play: false,
        once: false,
        any_turn: false,
        additional,
        spend_as: crate::modify::SpendAs::Normal,
        when: None,
        any_cast: false,
        riders: Vec::new(),
        limit: None,
    }
}

/// The wordings of a rule `c8_eg_cast_itself` reads, none for another rule.
pub fn c8_eg_texts(rule: &GameRule, condition: Option<&Condition>, zone: ZoneKind) -> Vec<String> {
    let GameRule::MayCast(permission) = rule else {
        return Vec::new();
    };
    // A land is played, a spell is cast: "you may play" is both.
    let expected = CastPermission {
        play: permission.play,
        ..c8_eg_permission(permission.additional.clone(), zone)
    };
    if *permission != expected {
        return Vec::new();
    }
    let act = if permission.play { "play" } else { "cast" };
    let mut base = match zone {
        ZoneKind::Exile => format!("You may {act} ~ from exile"),
        _ => format!("You may {act} ~ from your graveyard"),
    };
    if let Some(cost) = &permission.additional {
        let Some(paying) = super::dk1d_by_paying::text(cost) else {
            return Vec::new();
        };
        base = format!("{base} {paying}");
    }
    let Some(condition) = condition else {
        return vec![base];
    };
    let long = super::as_long_as::texts(condition)
        .into_iter()
        .map(|text| format!("{base} as long as {text}"));
    let when = super::conditional::condition_texts(condition)
        .into_iter()
        .chain(super::facts::texts(condition))
        .map(|text| format!("{base} if {text}"));
    long.chain(when).collect()
}
