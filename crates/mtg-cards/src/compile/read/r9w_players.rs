//! The players for whom a fact holds (`Ref::PlayersWhere`), written back: "for each opponent who lost life this
//! turn", "for each graveyard with seven or more cards in it", "where X is the number of opponents who have three or
//! more poison counters", "if an opponent was dealt damage this turn" and "a player ... if it's not their turn". No
//! template reads them: only the proposal checker writes them.

use crate::seek::Seek as _;
use mtg_core::card::CardType;

use super::amounts::count_word;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::{Amount, Cmp, Condition, CounterKind, TurnTally};

/// A fact about one player, as the words after the singular and the plural noun.
struct Fact {
    one: String,
    many: Vec<String>,
}

/// "seven or more": a number at least 2 in words, then "or more".
fn or_more(right: &Amount) -> Option<String> {
    let Amount::Fixed(number) = right else {
        return None;
    };
    let number = u32::try_from(*number).ok().filter(|number| *number > 1)?;
    Some(format!("{} or more", count_word(number)?))
}

/// The cards a player owns in one zone: `[OwnedBy You, In zone]`.
fn owned_in(selector: &Selector) -> Option<ZoneKind> {
    match selector.0.as_slice() {
        [Pred::OwnedBy(Ref::You), Pred::In(zone)] => Some(*zone),
        _ => None,
    }
}

/// The plural noun of the permanents of a type `who` controls: `[Type kind, ControlledBy who]`.
fn controlled(selector: &Selector, who: &Ref) -> Option<&'static str> {
    let [Pred::Type(kind), Pred::ControlledBy(by)] = selector.0.as_slice() else {
        return None;
    };
    (by == who).then_some(())?;
    Some(match kind {
        CardType::Land => "lands",
        CardType::Creature => "creatures",
        CardType::Artifact => "artifacts",
        CardType::Enchantment => "enchantments",
        _ => return None,
    })
}

/// A comparison of the player tested with the player who asks: "who controls more lands than you", "who controls
/// fewer creatures than you", "who controls at least two more lands than you".
fn than_you(left: &Amount, op: Cmp, right: &Amount) -> Option<Fact> {
    let Amount::Count(theirs) = left else {
        return None;
    };
    let noun = controlled(theirs, &Ref::You)?;
    let (mine, more) = match right {
        Amount::Sum(parts) => match parts.as_slice() {
            [Amount::Count(mine), Amount::Fixed(more)] => (mine, Some(*more)),
            _ => return None,
        },
        Amount::Count(mine) => (mine, None),
        _ => return None,
    };
    (controlled(mine, &Ref::Asker)? == noun).then_some(())?;
    let how = match (op, more) {
        (Cmp::Gt, None) => "more".to_owned(),
        (Cmp::Lt, None) => "fewer".to_owned(),
        (Cmp::Ge, Some(more)) => {
            let more = u32::try_from(more).ok().filter(|more| *more >= 2)?;
            format!("at least {} more", count_word(more)?)
        }
        _ => return None,
    };
    Some(Fact {
        one: format!("who controls {how} {noun} than you"),
        many: vec![format!("who control {how} {noun} than you")],
    })
}

/// What an amount counts of the player `who` names: the verb and the words before "than you do", such as "has" and
/// "cards in hand".
fn clread23_held(amount: &Amount, who: &Ref) -> Option<(&'static str, String)> {
    let selector = match amount {
        Amount::Life(of) if of == who => return Some(("has", "life".to_owned())),
        Amount::Count(selector) => selector,
        _ => return None,
    };
    if let Some(noun) = controlled(selector, who) {
        return Some(("controls", noun.to_owned()));
    }
    let owner = Pred::OwnedBy(who.clone());
    selector.0.contains(&owner).then_some(())?;
    let rest: Vec<&Pred> = selector.0.iter().filter(|pred| **pred != owner).collect();
    let words = match rest.as_slice() {
        [Pred::In(ZoneKind::Hand)] => "cards in hand".to_owned(),
        [Pred::In(ZoneKind::Graveyard)] => "cards in their graveyard".to_owned(),
        [Pred::Type(kind), Pred::In(ZoneKind::Graveyard)]
        | [Pred::In(ZoneKind::Graveyard), Pred::Type(kind)] => {
            format!(
                "{} cards in their graveyard",
                format!("{kind:?}").to_lowercase()
            )
        }
        _ => return None,
    };
    Some(("has", words))
}

/// "opponent who has at least two more cards in hand than you do as you activate this ability": the players a target
/// is chosen from (`Targetable::Clread23AsChosen`), one amount of theirs compared with the same of the chooser.
pub(super) fn clread23_as_chosen(among: &Ref) -> Option<String> {
    let Ref::PlayersWhere { who, test } = among else {
        return None;
    };
    let Condition::Compare { left, op, right } = &**test else {
        return None;
    };
    // The amount and the number added to it, at least two ("at least two more").
    let added = |amount: &Amount| match amount {
        Amount::Sum(parts) => match parts.as_slice() {
            [of, Amount::Fixed(more)] if *more >= 2 => {
                Some((of.clone(), u32::try_from(*more).ok()))
            }
            _ => None,
        },
        of => Some((of.clone(), None)),
    };
    let ((theirs, fewer), (mine, more)) = (added(left)?, added(right)?);
    let (verb, noun) = clread23_held(&theirs, &Ref::You)?;
    (clread23_held(&mine, &Ref::Asker)?.1 == noun).then_some(())?;
    let less = if noun == "life" { "less" } else { "fewer" };
    let how = match (op, fewer, more) {
        (Cmp::Gt, None, None) => "more".to_owned(),
        (Cmp::Lt, None, None) => less.to_owned(),
        (Cmp::Ge, None, Some(more)) => format!("at least {} more", count_word(more)?),
        (Cmp::Le, Some(fewer), None) => format!("at least {} {less}", count_word(fewer)?),
        _ => return None,
    };
    let player = self::noun(who)?.0;
    Some(format!(
        "{player} who {verb} {how} {noun} than you do as you activate this ability"
    ))
}

/// The fact the test states about the player "you" names.
fn fact(test: &Condition) -> Option<Fact> {
    if let Condition::VotedAs {
        with: Ref::Asker,
        same,
    } = test
    {
        let voted = if *same {
            "who voted for a choice you voted for"
        } else {
            "who voted for a choice you didn't vote for"
        };
        return Some(Fact {
            one: voted.to_owned(),
            many: vec![voted.to_owned()],
        });
    }
    let Condition::Compare { left, op, right } = test else {
        return None;
    };
    if let Some(found) = than_you(left, *op, right) {
        return Some(found);
    }
    if *op != Cmp::Ge {
        return None;
    }
    let one = |text: &str| {
        Some(Fact {
            one: text.to_owned(),
            many: vec![text.to_owned()],
        })
    };
    match left {
        Amount::Tallied {
            who: Ref::You,
            what: TurnTally::LifeLost,
        } if *right == Amount::Fixed(1) => one("who lost life this turn"),
        Amount::Tallied {
            who: Ref::You,
            what: TurnTally::Attackers,
        } if *right == Amount::Fixed(1) => Some(Fact {
            one: "who attacked this turn".to_owned(),
            many: vec!["who attacked this turn".to_owned()],
        }),
        Amount::Tallied {
            who: Ref::You,
            what: TurnTally::DamageTaken,
        } if *right == Amount::Fixed(1) => Some(Fact {
            one: "who was dealt damage this turn".to_owned(),
            many: vec!["who were dealt damage this turn".to_owned()],
        }),
        Amount::Tallied {
            who: Ref::You,
            what: what @ (TurnTally::CombatDamageTaken | TurnTally::NoncombatDamageTaken),
        } if *right == Amount::Fixed(1) => {
            let kind = super::e16a_history::damage_kind(*what)?;
            Some(Fact {
                one: format!("who was dealt {kind} damage this turn"),
                many: vec![
                    format!("who were dealt {kind} damage this turn"),
                    format!("that were dealt {kind} damage this turn"),
                ],
            })
        }
        Amount::Counters {
            on: Ref::You,
            counter: CounterKind::Poison,
        } => {
            let n = or_more(right)?;
            Some(Fact {
                one: format!("with {n} poison counters"),
                many: vec![
                    format!("who have {n} poison counters"),
                    format!("with {n} poison counters"),
                ],
            })
        }
        Amount::Count(of) if owned_in(of) == Some(ZoneKind::Hand) => {
            one(&format!("with {} cards in hand", or_more(right)?))
        }
        _ => None,
    }
}

/// "for each ..." of the players a fact holds for: "opponent who lost life this turn", "graveyard with seven or more
/// cards in it".
pub(super) fn r9w_each_text(counted: &Amount) -> Option<String> {
    let Amount::Players(Ref::PlayersWhere { who, test }) = counted else {
        return None;
    };
    if let Some(graveyard) = graveyards(who, test, false) {
        return Some(graveyard);
    }
    Some(format!("{} {}", noun(who)?.0, fact(test)?.one))
}

/// "the number of ..." of the players a fact holds for: "the number of opponents who have three or more poison
/// counters", "the number of your opponents with four or more cards in hand".
pub(super) fn r9w_number_texts(counted: &Amount) -> Vec<String> {
    let Amount::Players(Ref::PlayersWhere { who, test }) = counted else {
        return Vec::new();
    };
    if let Some(graveyard) = graveyards(who, test, true) {
        return vec![format!("the number of {graveyard}")];
    }
    let (Some((_, many)), Some(fact)) = (noun(who), fact(test)) else {
        return Vec::new();
    };
    let mut texts = Vec::new();
    for tail in &fact.many {
        texts.push(format!("the number of {many} {tail}"));
        if **who == Ref::Opponents {
            texts.push(format!("the number of your {many} {tail}"));
        }
    }
    texts
}

/// The players as a noun: ("opponent", "opponents"), ("player", "players").
fn noun(who: &Ref) -> Option<(&'static str, &'static str)> {
    match who {
        Ref::Opponents => Some(("opponent", "opponents")),
        Ref::EachPlayer => Some(("player", "players")),
        _ => None,
    }
}

/// Each player's graveyard with N or more cards: "graveyard with seven or more cards in it".
fn graveyards(who: &Ref, test: &Condition, many: bool) -> Option<String> {
    let Condition::Compare {
        left: Amount::Count(of),
        op: Cmp::Ge,
        right,
    } = test
    else {
        return None;
    };
    (*who == Ref::EachPlayer && owned_in(of) == Some(ZoneKind::Graveyard)).then_some(())?;
    let n = or_more(right)?;
    Some(if many {
        format!("graveyards with {n} cards in them")
    } else {
        format!("graveyard with {n} cards in it")
    })
}

/// At least one of the players has the fact of the turn: "an opponent was dealt damage this turn" (its negation is
/// "unless" the same words).
pub(super) fn r9w_some_text(left: &Amount, op: Cmp, right: &Amount) -> Option<String> {
    let Amount::Players(Ref::PlayersWhere { who, test }) = left else {
        return None;
    };
    (op == Cmp::Ge && *right == Amount::Fixed(1)).then_some(())?;
    let (one, _) = noun(who)?;
    let Condition::Compare {
        left: Amount::Tallied {
            who: Ref::You,
            what,
        },
        op: Cmp::Ge,
        right: tested,
    } = &**test
    else {
        return None;
    };
    (*tested == Amount::Fixed(1)).then_some(())?;
    let verb = match what {
        TurnTally::DamageTaken => "was dealt damage this turn",
        TurnTally::LifeLost => "lost life this turn",
        _ => return None,
    };
    let article = if one.starts_with('o') { "an" } else { "a" };
    Some(format!("{article} {one} {verb}"))
}

/// The players whose turn it is not: "a player" with "if it's not their turn", and who they are.
pub(super) fn r9w_off_turn(who: &Ref) -> Option<&'static str> {
    let Ref::PlayersWhere { who, test } = who else {
        return None;
    };
    let Condition::Not(inner) = &**test else {
        return None;
    };
    (**inner == Condition::YourTurn).then_some(())?;
    noun(who).map(|(one, _)| one)
}

/// "..., ~ deals 4 damage to them.": the one player of the event ("a player casts", "each player's upkeep") is "them"
/// where the data writes "that player".
pub(super) fn r9w_damage_them(texts: &[String]) -> Vec<String> {
    texts
        .iter()
        .filter(|text| {
            text.matches("that player").count() == 1
                && (text.starts_with("Whenever a player ")
                    || text.starts_with("At the beginning of each player's "))
        })
        .filter_map(|text| {
            let at = text.place_of(" damage to that player")?;
            let (head, tail) = text.split_at(at);
            Some(format!(
                "{head}{}",
                tail.swap_once(" damage to that player", " damage to them")
            ))
        })
        .collect()
}

/// "Whenever a player casts a spell, if it's not their turn": a spell cast by a player out of their own turn.
pub(super) fn r9w_cast_text(what: &Selector, by: &Ref) -> Option<String> {
    let Ref::PlayersWhere { who, .. } = by else {
        return None;
    };
    r9w_off_turn(by)?;
    let cast = super::c4_cast_hand::cast_text(what, who)?;
    Some(format!("{cast}, if it's not their turn"))
}

/// "target opponent who lost life this turn": one target among the players a fact holds for (`Targetable::PlayerAmong`).
pub(super) fn r9w_target_text(among: &Ref) -> Option<String> {
    let Ref::PlayersWhere { who, test } = among else {
        return None;
    };
    Some(format!("target {} {}", noun(who)?.0, fact(test)?.one))
}

/// "each player who controls the fewest creatures": the players whose count of their own permanents of a type is the
/// smallest among all players (`Amount::Smallest`); none for any other group.
pub(super) fn r408_fewest_players(group: &Ref) -> Option<String> {
    let Ref::PlayersWhere { who, test } = group else {
        return None;
    };
    (**who == Ref::EachPlayer).then_some(())?;
    let Condition::Compare {
        left: Amount::Count(mine),
        op: Cmp::Le,
        right: Amount::Smallest { who: among, of },
    } = &**test
    else {
        return None;
    };
    (mine == of && *among == Ref::EachPlayer).then_some(())?;
    let noun = controlled(mine, &Ref::You)?;
    Some(format!("each player who controls the fewest {noun}"))
}
