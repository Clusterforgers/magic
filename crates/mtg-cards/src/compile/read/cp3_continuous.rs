//! cp3: continuous effects the way the print says them. A static ability's condition goes after its sentence ("as long as
//! ...") or before it ("As long as ..., "), and the object the condition and the sentence both name is "it" the second
//! time ("As long as enchanted creature is black, it gets +1/+1", "This creature gets +3/+0 as long as it has three or
//! more oil counters on it"). A condition is said in one shape whatever shape its data keeps: one object counted is
//! whether it matches ("~ is equipped"), a count in a selector is the count compared ("there are exactly three tide
//! counters on ~"), and a creature an Aura enchants is a creature without saying so.

use mtg_core::card::{CardType, Subtype};
use mtg_core::color::Color;

use super::amounts::count_word;
use super::selectors::{Form, color_name, phrase_text};
use super::triggers::article;
use crate::ability::Ability;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::{Amount, Cmp, Condition, CounterKind, StatKind, TallyEvent, TurnTally};

/// A condition in words: with the object it is about named, and with "it" for that object.
pub(super) struct Held {
    /// The words after "as long as" with the object named: "enchanted creature is black".
    pub(super) named: String,
    /// The words with "it" for the object: "it's black"; none when the condition names no object.
    pub(super) it: Option<String>,
    /// The object the condition is about.
    about: Option<Ref>,
}

impl Held {
    /// A condition about no one object.
    fn plain(named: String) -> Self {
        Held {
            named,
            it: None,
            about: None,
        }
    }
}

/// The wordings of the continuous effects and static conditions of the ability that the other writers have no words for.
pub(super) fn cp3_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    cp3_static_wordings(ability, texts);
    super::cp3_counted::cp3_counted_wordings(ability, written, texts);
    super::cp3_effects::cp3_effect_wordings(ability, written, texts);
}

/// Two statics of the same objects under a condition and under its opposite, said as one: "Enchanted creature gets +2/+1
/// as long as it's black. Otherwise, it gets -1/-2."
pub(super) fn cp3_otherwise_texts(
    first: &Ability,
    second: &Ability,
    written: fn(&Ability) -> Vec<String>,
) -> Vec<String> {
    let (
        Ability::Static {
            affected,
            condition: Some(held),
            ..
        },
        Ability::Static {
            affected: same,
            mods,
            condition: Some(opposite),
            defining: false,
            from: ZoneKind::Battlefield,
        },
    ) = (first, second)
    else {
        return Vec::new();
    };
    if affected != same || !negated(held, opposite) {
        return Vec::new();
    }
    let predicates = super::statics::predicate_variants(mods, false, false, true);
    let mut found = Vec::new();
    for sentence in written(first) {
        let sentence = sentence.trim_end_matches('.');
        for predicate in &predicates {
            let text = format!("{sentence}. Otherwise, it {predicate}.");
            if !found.contains(&text) {
                found.push(text);
            }
        }
    }
    found
}

/// Whether the second condition is the first's opposite: its negation, or the same test with one quality negated ("is
/// black" and "is not black").
fn negated(held: &Condition, other: &Condition) -> bool {
    if let Condition::Not(inner) = other {
        return **inner == *held;
    }
    let one_negated = |first: &[Pred], second: &[Pred]| {
        let differ: Vec<(&Pred, &Pred)> = first
            .iter()
            .zip(second)
            .filter(|(one, two)| one != two)
            .collect();
        first.len() == second.len()
            && matches!(differ.as_slice(), [(one, Pred::Not(two))] if **two == **one)
    };
    match (held, other) {
        (
            Condition::Matches {
                subject,
                selector: Selector(first),
            },
            Condition::Matches {
                subject: same,
                selector: Selector(second),
            },
        ) => subject == same && one_negated(first, second),
        (
            Condition::Compare {
                left: Amount::Count(Selector(first)),
                op,
                right,
            },
            Condition::Compare {
                left: Amount::Count(Selector(second)),
                op: same_op,
                right: same_right,
            },
        ) => op == same_op && right == same_right && one_negated(first, second),
        _ => false,
    }
}

/// The wordings of a static ability whose condition no other writer words, before or after its sentence.
fn cp3_static_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::Static {
        affected,
        mods,
        condition: Some(held),
        defining: false,
        from: ZoneKind::Battlefield,
    } = ability
    else {
        return;
    };
    let helds = cp3_held(held);
    if helds.is_empty() {
        return;
    }
    let itself = *affected == Ref::This;
    let mut found = Vec::new();
    for (subject, plural) in super::statics::subjects(affected, true) {
        let lowered = lowered(&subject);
        for predicate in super::statics::predicate_variants(mods, plural, itself, true) {
            for held in &helds {
                let same = held.about.as_ref() == Some(affected) && !plural;
                found.push(format!("{subject} {predicate} as long as {}", held.named));
                found.push(format!("As long as {}, {lowered} {predicate}", held.named));
                if same && let Some(it) = &held.it {
                    found.push(format!("{subject} {predicate} as long as {it}"));
                }
                // The card the condition names is "it" in the sentence after it.
                if same || (itself && held.named.contains('~')) {
                    found.push(format!(
                        "As long as {}, {}",
                        held.named,
                        it_does(&predicate)
                    ));
                }
            }
        }
    }
    // A named card is "him" or "her" in the print where the writers say "it": "as long as ~ has a conqueror counter on him".
    let named: Vec<String> = found
        .iter()
        .filter(|text| text.contains("~ has ") && text.contains(" on it"))
        .flat_map(|text| [" on him", " on her"].map(|own| text.replacen(" on it", own, 1)))
        .collect();
    for text in found.into_iter().chain(named) {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// "it gets +1/+1", "it's goaded": the sentence with "it" for its subject.
fn it_does(predicate: &str) -> String {
    match predicate.strip_prefix("is ") {
        Some(rest) => format!("it's {rest}"),
        None => format!("it {predicate}"),
    }
}

/// The subject after a leading condition: lowered, except the card's own name and a subtype that opens it.
fn lowered(subject: &str) -> String {
    let mut chars = subject.chars();
    match chars.next() {
        Some(first) if subject.starts_with("Enchanted ") || subject.starts_with("Equipped ") => {
            first.to_lowercase().chain(chars).collect()
        }
        Some(first) if subject.starts_with("Each ") || subject.starts_with("All ") => {
            first.to_lowercase().chain(chars).collect()
        }
        Some(_)
            if subject.split_whitespace().next().is_some_and(|word| {
                word.chars().next().is_some_and(char::is_uppercase) && !is_common_word(word)
            }) =>
        {
            subject.to_owned()
        }
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A word that opens a subject in lower case after a leading condition ("Creatures you control", "Other ...").
fn is_common_word(word: &str) -> bool {
    matches!(
        word,
        "Creatures"
            | "You"
            | "Other"
            | "Creature"
            | "Tapped"
            | "Untapped"
            | "Attacking"
            | "Blocking"
            | "Nonartifact"
            | "Artifact"
            | "Artifacts"
            | "Lands"
            | "Each"
            | "All"
    )
}

/// The condition in every shape a card says it, once its data is put in one shape.
pub(super) fn cp3_held(condition: &Condition) -> Vec<Held> {
    let condition = normal(condition);
    let mut found = held_own(&condition);
    if found.is_empty() {
        let about = super::as_long_as::subject_of(&condition);
        found.extend(
            super::as_long_as::texts(&condition)
                .into_iter()
                .filter(|text| !text.starts_with("it") || about.is_none())
                .map(|named| Held {
                    named,
                    it: None,
                    about: about.clone(),
                }),
        );
    }
    found
}

/// The condition in one shape: one object counted is whether it matches, a count in a selector is the count compared,
/// and the creature an Aura or Equipment is on is a creature without saying so.
fn normal(condition: &Condition) -> Condition {
    match condition {
        Condition::Compare {
            left: Amount::Count(Selector(preds)),
            op: Cmp::Ge,
            right: Amount::Fixed(1),
        } => {
            let one = preds.iter().find_map(|pred| match pred {
                Pred::This => Some(Ref::This),
                Pred::Is(Ref::Attached) => Some(Ref::Attached),
                _ => None,
            });
            match one {
                Some(subject) => normal(&Condition::Matches {
                    subject,
                    selector: Selector(
                        preds
                            .iter()
                            .filter(|pred| !matches!(pred, Pred::This | Pred::Is(Ref::Attached)))
                            .cloned()
                            .collect(),
                    ),
                }),
                None => condition.clone(),
            }
        }
        Condition::Matches { subject, selector } => {
            if let [Pred::CounterCount { kind, op, to }] = selector.0.as_slice() {
                return Condition::Compare {
                    left: Amount::Counters {
                        on: subject.clone(),
                        counter: kind.clone(),
                    },
                    op: *op,
                    right: Amount::Fixed(i32::try_from(*to).unwrap_or(i32::MAX)),
                };
            }
            // "~ has a conqueror counter on it": a counter of a kind is one or more of them.
            if let [Pred::HasCounter(kind)] = selector.0.as_slice() {
                return Condition::Compare {
                    left: Amount::Counters {
                        on: subject.clone(),
                        counter: kind.clone(),
                    },
                    op: Cmp::Ge,
                    right: Amount::Fixed(1),
                };
            }
            let creature = Pred::Type(CardType::Creature);
            if *subject == Ref::Attached && selector.0.len() > 1 && selector.0.contains(&creature) {
                return Condition::Matches {
                    subject: subject.clone(),
                    selector: Selector(
                        selector
                            .0
                            .iter()
                            .filter(|pred| **pred != creature)
                            .cloned()
                            .collect(),
                    ),
                };
            }
            condition.clone()
        }
        // Counts added up are one or more when one of them is: "you control a Desert or there is a Desert card in your
        // graveyard".
        Condition::Compare {
            left: Amount::Sum(parts),
            op: Cmp::Ge,
            right: Amount::Fixed(1),
        } if parts.len() == 2 && parts.iter().all(is_tally) => Condition::Any(
            parts
                .iter()
                .map(|part| {
                    normal(&Condition::Compare {
                        left: part.clone(),
                        op: Cmp::Ge,
                        right: Amount::Fixed(1),
                    })
                })
                .collect(),
        ),
        Condition::All(parts) => Condition::All(parts.iter().map(normal).collect()),
        Condition::Any(parts) => Condition::Any(parts.iter().map(normal).collect()),
        _ => condition.clone(),
    }
}

/// Whether the amount counts things, so it is never below zero.
fn is_tally(amount: &Amount) -> bool {
    matches!(
        amount,
        Amount::Count(_) | Amount::Tally { .. } | Amount::Tallied { .. }
    )
}

/// The names of the object a condition is about, as the subject of "is" or "has".
fn names(subject: &Ref) -> Vec<&'static str> {
    match subject {
        Ref::This => vec!["~"],
        Ref::Attached => vec![
            "enchanted creature",
            "equipped creature",
            "enchanted land",
            "enchanted permanent",
        ],
        _ => Vec::new(),
    }
}

/// A condition about one object said with its name and with "it": "enchanted creature is black" and "it's black".
fn about(subject: &Ref, verb: &str, rest: &str) -> Vec<Held> {
    let it = if verb == "is" {
        format!("it's {rest}")
    } else {
        format!("it {verb} {rest}")
    };
    names(subject)
        .into_iter()
        .map(|name| Held {
            named: format!("{name} {verb} {rest}"),
            it: Some(it.clone()),
            about: Some(subject.clone()),
        })
        .collect()
}

/// The conditions this writer words.
fn held_own(condition: &Condition) -> Vec<Held> {
    match condition {
        Condition::Matches { subject, selector } => matched(subject, selector),
        Condition::Compare { left, op, right } => compared(left, *op, right),
        Condition::All(parts) => joined(parts, "and"),
        Condition::Any(parts) => joined(parts, "or"),
        Condition::YourTurn => vec![Held::plain("it's your turn".to_owned())],
        _ => Vec::new(),
    }
}

/// "C1 and C2", "C1 or C2": each part in its words, the first wording of each.
fn joined(parts: &[Condition], word: &str) -> Vec<Held> {
    let [first, second] = parts else {
        return Vec::new();
    };
    let words = |part: &Condition| -> Vec<String> {
        let own = held_own(part);
        if own.is_empty() {
            super::as_long_as::texts(part)
        } else {
            own.into_iter().map(|held| held.named).collect()
        }
    };
    let (firsts, seconds) = (words(first), words(second));
    let mut found = Vec::new();
    // The parts in either order, and the words both open with said once ("you control A or B").
    for (ones, twos) in [(&firsts, &seconds), (&seconds, &firsts)] {
        for one in ones {
            for two in twos {
                found.push(Held::plain(format!("{one} {word} {two}")));
                if let (Some(rest), Some(other)) = (
                    one.strip_prefix("you control "),
                    two.strip_prefix("you control "),
                ) {
                    found.push(Held::plain(format!("you control {rest} {word} {other}")));
                }
            }
        }
    }
    found
}

/// What an object is or has: a color, a state, a kind, being equipped or controlled by you.
fn matched(subject: &Ref, selector: &Selector) -> Vec<Held> {
    if names(subject).is_empty() {
        return Vec::new();
    }
    if let Some(color) = most_common_color(selector) {
        let named = format!(
            "{color} is the most common color among all permanents or is tied for most common"
        );
        return vec![Held::plain(named)];
    }
    match selector.0.as_slice() {
        [Pred::ControlledBy(Ref::You)] => {
            return names(subject)
                .into_iter()
                .map(|name| Held {
                    named: format!("you control {name}"),
                    it: Some("you control it".to_owned()),
                    about: Some(subject.clone()),
                })
                .collect();
        }
        [Pred::HasAttached(Selector(attached))]
            if attached.as_slice() == [Pred::Subtype(Subtype("Equipment".to_owned()))] =>
        {
            return about(subject, "is", "equipped");
        }
        _ => {}
    }
    if let Some(rest) = negated_states(selector) {
        return about(subject, "isn't", &rest);
    }
    let mut adjectives = Vec::new();
    let mut kinds: Vec<Pred> = Vec::new();
    for pred in &selector.0 {
        match pred {
            Pred::Color(shade) => adjectives.push(color_name(*shade).to_owned()),
            other => match state_word(other) {
                Some(word) => adjectives.push(word.to_owned()),
                None => kinds.push(other.clone()),
            },
        }
    }
    let rest = if kinds.is_empty() {
        if adjectives.is_empty() {
            return Vec::new();
        }
        adjectives.join(" and ")
    } else {
        if !adjectives.is_empty() {
            return Vec::new();
        }
        // A land of a basic land type is a land without saying so: "enchanted land is a basic Mountain".
        let land = Pred::Type(CardType::Land);
        if kinds.contains(&land)
            && kinds
                .iter()
                .any(|pred| matches!(pred, Pred::Subtype(kind) if is_basic_land_type(kind)))
        {
            kinds.retain(|pred| *pred != land);
        }
        let Some(noun) = phrase_text(&Selector(kinds), Form::Subject) else {
            return Vec::new();
        };
        format!("{} {noun}", article(&noun))
    };
    about(subject, "is", &rest)
}

/// Whether the subtype is a basic land type.
pub(super) fn is_basic_land_type(kind: &Subtype) -> bool {
    matches!(
        kind.0.as_str(),
        "Plains" | "Island" | "Swamp" | "Mountain" | "Forest"
    )
}

/// A state an object is in, as its adjective.
fn state_word(pred: &Pred) -> Option<&'static str> {
    Some(match pred {
        Pred::Attacking => "attacking",
        Pred::Blocking => "blocking",
        Pred::Tapped => "tapped",
        Pred::Untapped => "untapped",
        Pred::Monstrous => "monstrous",
        _ => return None,
    })
}

/// "attacking or blocking" for a selector of states it is not in.
fn negated_states(selector: &Selector) -> Option<String> {
    let words: Vec<&str> = selector
        .0
        .iter()
        .map(|pred| match pred {
            Pred::Not(inner) => state_word(inner),
            _ => None,
        })
        .collect::<Option<_>>()?;
    (!words.is_empty()).then(|| words.join(" or "))
}

/// The color of "X is the most common color among all permanents or is tied for most common": the selector compares the
/// permanents of one color with those of each other color.
fn most_common_color(selector: &Selector) -> Option<&'static str> {
    let mut one: Option<Color> = None;
    let mut others = Vec::new();
    for pred in &selector.0 {
        let Pred::Test {
            left: Amount::Count(Selector(left)),
            op: Cmp::Ge,
            right: Amount::Count(Selector(right)),
        } = pred
        else {
            return None;
        };
        let ([Pred::Color(this)], [Pred::Color(other)]) = (left.as_slice(), right.as_slice())
        else {
            return None;
        };
        if one.is_some_and(|seen| seen != *this) {
            return None;
        }
        one = Some(*this);
        others.push(*other);
    }
    let this = one?;
    let every = [
        Color::White,
        Color::Blue,
        Color::Black,
        Color::Red,
        Color::Green,
    ];
    let all = every
        .iter()
        .filter(|shade| **shade != this)
        .all(|shade| others.contains(shade));
    (all && others.len() == 4).then(|| color_name(this))
}

/// A number as a card writes it in a condition: a word up to twenty.
fn number(value: i32) -> Option<String> {
    let value = u32::try_from(value).ok()?;
    Some(count_word(value).map_or_else(|| value.to_string(), str::to_owned))
}

/// A comparison of a count with a number, or of two amounts.
#[allow(clippy::too_many_lines)]
fn compared(left: &Amount, op: Cmp, right: &Amount) -> Vec<Held> {
    // "you have more cards in hand than each opponent".
    if let (
        Amount::Count(Selector(mine)),
        Cmp::Gt,
        Amount::Largest {
            who: Ref::Opponents,
            of,
        },
    ) = (left, op, right)
        && is_cards_of(mine, ZoneKind::Hand, &Ref::You)
        && is_cards_of(&of.0, ZoneKind::Hand, &Ref::You)
    {
        return vec![Held::plain(
            "you have more cards in hand than each opponent".to_owned(),
        )];
    }
    // "your life total is greater than your starting life total".
    if let (Amount::Life(Ref::You), Amount::StartingLife(Ref::You)) = (left, right) {
        let relation = match op {
            Cmp::Gt => "greater than",
            Cmp::Ge => "greater than or equal to",
            Cmp::Lt => "less than",
            Cmp::Le => "less than or equal to",
            _ => return Vec::new(),
        };
        return vec![Held::plain(format!(
            "your life total is {relation} your starting life total"
        ))];
    }
    let Amount::Fixed(count) = right else {
        return Vec::new();
    };
    let count = *count;
    let Some(many) = number(count) else {
        return Vec::new();
    };
    let at_least = |noun: &str| -> Option<String> {
        match op {
            Cmp::Ge => Some(format!("{many} or more {noun}")),
            _ => None,
        }
    };
    match left {
        // Level up and station say these counters as a keyword line ("LEVEL 4+", "STATION 8+"), never as a condition.
        Amount::Counters {
            on: Ref::This,
            counter,
        } if *counter == CounterKind::Charge
            || *counter == CounterKind::Other("level".to_owned()) =>
        {
            Vec::new()
        }
        Amount::Counters { on, counter } => {
            let Some(kind) = super::counters::kind_text(counter) else {
                return Vec::new();
            };
            let held = match (op, count) {
                (Cmp::Eq, 1) => format!("exactly one {kind} counter"),
                (Cmp::Eq, _) => format!("exactly {many} {kind} counters"),
                (Cmp::Ge, 1) => format!("{} {kind} counter", article(kind)),
                (Cmp::Ge, _) => format!("{many} or more {kind} counters"),
                _ => return Vec::new(),
            };
            let be = if count == 1 { "is" } else { "are" };
            let mut found = about(on, "has", &format!("{held} on it"));
            found.extend(
                names(on)
                    .into_iter()
                    .map(|name| Held::plain(format!("there {be} {held} on {name}"))),
            );
            found
        }
        Amount::Count(selector) => counted(selector, op, count, &many),
        // "an opponent has eight or more cards in their graveyard", "there are ten or more cards in a single graveyard".
        Amount::Largest { who, of } if is_cards_of(&of.0, ZoneKind::Graveyard, &Ref::You) => {
            let Some(cards) = at_least("cards") else {
                return Vec::new();
            };
            match who {
                Ref::Opponents => vec![Held::plain(format!(
                    "an opponent has {cards} in their graveyard"
                ))],
                Ref::EachPlayer => vec![
                    Held::plain(format!("there are {cards} in a single graveyard")),
                    Held::plain(format!("a player has {cards} in their graveyard")),
                ],
                _ => Vec::new(),
            }
        }
        Amount::Distinct {
            of,
            stat: StatKind::ManaValue,
        } if is_cards_of(&of.0, ZoneKind::Graveyard, &Ref::You) => at_least("mana values")
            .map(|values| Held::plain(format!("there are {values} among cards in your graveyard")))
            .into_iter()
            .collect(),
        Amount::CardTypes(Selector(of)) if is_exiled_with_this(of) => at_least("card types")
            .map(|types| Held::plain(format!("there are {types} among cards exiled with ~")))
            .into_iter()
            .collect(),
        Amount::Doors(Selector(of))
            if of.as_slice()
                == [
                    Pred::Subtype(Subtype("Room".to_owned())),
                    Pred::ControlledBy(Ref::You),
                ] =>
        {
            at_least("unlocked doors")
                .map(|doors| Held::plain(format!("there are {doors} among Rooms you control")))
                .into_iter()
                .collect()
        }
        Amount::Tally {
            event: TallyEvent::SpellCast,
            who: Ref::EachPlayer,
            filter: Selector(filter),
        } if filter.as_slice() == [Pred::ControlledBy(Ref::You)] => {
            let spells = if count == 1 {
                Some("a spell".to_owned())
            } else {
                at_least("spells")
            };
            spells
                .map(|spells| Held::plain(format!("you've cast {spells} this turn")))
                .into_iter()
                .collect()
        }
        Amount::Tallied {
            who: Ref::You,
            what: TurnTally::Sacrificed,
        } if op == Cmp::Ge && count == 1 => vec![
            Held::plain("you sacrificed a permanent this turn".to_owned()),
            Held::plain("you've sacrificed a permanent this turn".to_owned()),
        ],
        // "a library has twenty or fewer cards in it".
        Amount::Players(Ref::PlayersWhere { who, test })
            if **who == Ref::EachPlayer && op == Cmp::Ge && count == 1 =>
        {
            let Condition::Compare {
                left: Amount::Count(Selector(cards)),
                op: Cmp::Le,
                right: Amount::Fixed(most),
            } = &**test
            else {
                return Vec::new();
            };
            if !is_cards_of(cards, ZoneKind::Library, &Ref::You) {
                return Vec::new();
            }
            number(*most)
                .map(|most| Held::plain(format!("a library has {most} or fewer cards in it")))
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Whether the selector is the cards a player owns in a zone, in either order.
fn is_cards_of(preds: &[Pred], zone: ZoneKind, owner: &Ref) -> bool {
    preds.len() == 2
        && preds.contains(&Pred::In(zone))
        && preds.contains(&Pred::OwnedBy(owner.clone()))
}

/// Whether the selector is the cards exiled with the card itself.
fn is_exiled_with_this(preds: &[Pred]) -> bool {
    preds.len() == 2
        && preds.contains(&Pred::ExiledWith(Ref::This))
        && preds.contains(&Pred::In(ZoneKind::Exile))
}

/// A count of objects compared with a number: by the zone they are in and who controls or owns them.
fn counted(selector: &Selector, op: Cmp, count: i32, many: &str) -> Vec<Held> {
    let preds = &selector.0;
    let plain = |text: String| vec![Held::plain(text)];
    // "there are no cards in your graveyard".
    if is_cards_of(preds, ZoneKind::Graveyard, &Ref::You) {
        return match (op, count) {
            (Cmp::Eq, 0) => plain("there are no cards in your graveyard".to_owned()),
            (Cmp::Ge, _) => plain(format!("there are {many} or more cards in your graveyard")),
            _ => Vec::new(),
        };
    }
    // "an opponent owns a card in exile".
    if is_cards_of(preds, ZoneKind::Exile, &Ref::Opponents) && op == Cmp::Ge && count == 1 {
        return plain("an opponent owns a card in exile".to_owned());
    }
    // "there are three or more cards exiled with this creature".
    if is_exiled_with_this(preds) && op == Cmp::Ge {
        let cards = if count == 1 {
            "a card".to_owned()
        } else {
            format!("{many} or more cards")
        };
        let be = if count == 1 { "is" } else { "are" };
        return plain(format!("there {be} {cards} exiled with ~"));
    }
    // "two or more creatures are blocking it".
    if let [Pred::Type(CardType::Creature), Pred::Blocks(Ref::This)] = preds.as_slice()
        && op == Cmp::Ge
        && count > 1
    {
        return plain(format!("{many} or more creatures are blocking it"));
    }
    // "the top card of your library is a creature card", "the top card of your library is black".
    let top = [
        Pred::In(ZoneKind::Library),
        Pred::OwnedBy(Ref::You),
        Pred::TopOfLibrary,
    ];
    if op == Cmp::Ge
        && count == 1
        && preds.len() == 4
        && top.iter().all(|pred| preds.contains(pred))
        && let Some(quality) = preds.iter().find(|pred| !top.contains(pred))
    {
        let is = match quality {
            Pred::Color(shade) => color_name(*shade).to_owned(),
            Pred::Type(kind) => {
                let noun = phrase_text(&Selector(vec![Pred::Type(*kind)]), Form::Subject)
                    .unwrap_or_default();
                if noun.is_empty() {
                    return Vec::new();
                }
                format!("{} {noun} card", article(&noun))
            }
            _ => return Vec::new(),
        };
        return plain(format!("the top card of your library is {is}"));
    }
    // Permanents: "you control a creature with ...", "any player controls a black permanent".
    if preds.iter().any(|pred| matches!(pred, Pred::In(_))) {
        return Vec::new();
    }
    let (who, rest): (&str, Vec<Pred>) = match preds
        .iter()
        .position(|pred| matches!(pred, Pred::ControlledBy(Ref::You | Ref::Opponents)))
    {
        Some(at) => {
            let who = match &preds[at] {
                Pred::ControlledBy(Ref::You) => "you control",
                _ => "an opponent controls",
            };
            let mut rest = preds.clone();
            rest.remove(at);
            (who, rest)
        }
        None => ("a player controls", preds.clone()),
    };
    if rest.is_empty() || op != Cmp::Ge {
        return Vec::new();
    }
    let noun_form = if count == 1 { Form::Subject } else { Form::All };
    let Some(noun) = phrase_text(&Selector(rest.clone()), noun_form) else {
        return Vec::new();
    };
    let quantity = if count == 1 {
        format!("{} {noun}", article(&noun))
    } else {
        format!("{many} or more {noun}")
    };
    let mut found = plain(format!("{who} {quantity}"));
    if who == "a player controls" {
        found.extend(plain(format!("any player controls {quantity}")));
    }
    found
}
