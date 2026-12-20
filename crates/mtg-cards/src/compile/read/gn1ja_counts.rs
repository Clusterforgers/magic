//! The intervening "if" of a counted condition (gn1ja): the state of ~ or the enchanted creature counted as one object
//! ("~ didn't attack this turn", "enchanted creature's power is 4 or greater"), what a player controls ("defending
//! player controls no Walls", "you control three or more permanents you don't own"), what is on the battlefield
//! ("there are no Zombies on the battlefield") and the events of the turn ("you didn't cast a spell this turn", "a
//! creature died under your control this turn").

use super::counters::kind_text;
use super::facts::quantity_texts;
use super::selectors::{Form, keyword_text, phrase_text};
use super::triggers::article;
use super::triggers::pattern_text;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::trigger::TriggerPattern;
use crate::value::{Amount, Cmp, Condition, StatKind, TallyEvent};
use mtg_core::card::{CardType, Subtype};

/// Whether a comparison with a fixed number asks for none, for at least one, or for at least a number.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Many {
    /// Equal to 0, or less than 1.
    None,
    /// Exactly this many.
    Exactly(u32),
    /// This many or more.
    AtLeast(u32),
}

/// The comparison with a fixed number as a quantity.
fn many(op: Cmp, right: &Amount) -> Option<Many> {
    let Amount::Fixed(number) = right else {
        return None;
    };
    let number = u32::try_from(*number).ok()?;
    Some(match (op, number) {
        (Cmp::Eq, 0) | (Cmp::Lt, 1) => Many::None,
        (Cmp::Eq, _) => Many::Exactly(number),
        (Cmp::Ge, 1..) => Many::AtLeast(number),
        (Cmp::Gt, _) => Many::AtLeast(number.checked_add(1)?),
        _ => return None,
    })
}

/// The wordings of a counted condition, after "if"; none when it is not one these writers word.
pub(super) fn gn1ja_phrases(condition: &Condition) -> Vec<String> {
    if let Condition::Any(either) = condition
        && let [first, second] = either.as_slice()
    {
        let seconds = gn1ja_phrases(second);
        return gn1ja_phrases(first)
            .iter()
            .flat_map(|one| seconds.iter().map(move |other| format!("{one} or {other}")))
            .collect();
    }
    let Condition::Compare { left, op, right } = condition else {
        return Vec::new();
    };
    if let (Amount::Count(more), Cmp::Gt, Amount::Count(fewer)) = (left, op, right) {
        return more_than_you(more, fewer);
    }
    let Some(many) = many(*op, right) else {
        return Vec::new();
    };
    match left {
        Amount::Count(Selector(preds)) => counted(preds, many),
        Amount::Tally {
            event,
            who,
            filter: Selector(filter),
        } => tallied(*event, who, filter, many),
        _ => Vec::new(),
    }
}

/// A count of objects: one object's state, what a player controls, what is on the battlefield, the cards in a library.
fn counted(preds: &[Pred], many: Many) -> Vec<String> {
    if let [Pred::This, state] = preds {
        return self_state(state, many);
    }
    let attached: Vec<&Pred> = preds
        .iter()
        .filter(|pred| {
            !matches!(
                pred,
                Pred::Is(Ref::Attached) | Pred::Type(CardType::Creature)
            )
        })
        .collect();
    if preds.contains(&Pred::Is(Ref::Attached))
        && let [state] = attached.as_slice()
        && matches!(many, Many::AtLeast(1) | Many::Exactly(1))
    {
        return attached_state(state);
    }
    if let [Pred::OwnedBy(Ref::You), Pred::In(ZoneKind::Library)]
    | [Pred::In(ZoneKind::Library), Pred::OwnedBy(Ref::You)] = preds
        && let Many::AtLeast(number @ 2..) = many
    {
        return quantity_texts(number)
            .into_iter()
            .map(|words| format!("you have {words} or more cards in your library"))
            .collect();
    }
    if many == Many::AtLeast(1)
        && let Some(card) = in_your_graveyard(preds)
    {
        return vec![format!(
            "there is {} {card} card in your graveyard",
            article(&card)
        )];
    }
    if preds.iter().any(|pred| matches!(pred, Pred::In(_))) {
        return Vec::new();
    }
    if many == Many::AtLeast(1)
        && let Some(texts) = greatest(preds)
    {
        return texts;
    }
    let mut rest = preds.to_vec();
    match rest
        .iter()
        .position(|pred| matches!(pred, Pred::ControlledBy(_)))
    {
        Some(at) => {
            let Pred::ControlledBy(who) = rest.remove(at) else {
                return Vec::new();
            };
            controlled(&who, &Selector(rest), many)
        }
        None => on_battlefield(&Selector(rest), many),
    }
}

/// The subjects of a sentence about ~ for the verb: "~ has", "it has"; "~ is", "it's".
fn subjects(verb: &str) -> [String; 2] {
    if verb == "is" {
        ["~ is".to_owned(), "it's".to_owned()]
    } else {
        [format!("~ {verb}"), format!("it {verb}")]
    }
}

/// Each subject of the verb before the words.
fn about_self(verb: &str, words: &str) -> Vec<String> {
    subjects(verb)
        .into_iter()
        .map(|subject| format!("{subject} {words}"))
        .collect()
}

/// The state of ~, counted as one object or none.
fn self_state(state: &Pred, many: Many) -> Vec<String> {
    match many {
        Many::AtLeast(1) | Many::Exactly(1) => self_holds(state),
        Many::None => self_lacks(state),
        Many::AtLeast(_) | Many::Exactly(_) => Vec::new(),
    }
}

/// "~ entered this turn", "it's enchanted", "~ has ten or more luck counters on it".
fn self_holds(state: &Pred) -> Vec<String> {
    match state {
        Pred::EnteredThisTurn => [
            about_self("entered", "this turn"),
            about_self("entered", "the battlefield this turn"),
        ]
        .concat(),
        Pred::AttackedThisTurn => about_self("attacked", "this turn"),
        Pred::DamagedThisTurn => about_self("was", "dealt damage this turn"),
        Pred::Renowned => about_self("is", "renowned"),
        Pred::In(ZoneKind::Command) => about_self("is", "in the command zone"),
        Pred::HasKeyword(keyword) => {
            keyword_text(keyword).map_or_default(|word| about_self("has", &word))
        }
        Pred::HasAnyCounter => [
            about_self("has", "counters on it"),
            about_self("has", "one or more counters on it"),
        ]
        .concat(),
        Pred::HasCounter(counter) => kind_text(counter).map_or_default(|kind| {
            [
                about_self("has", &format!("{} {kind} counter on it", article(kind))),
                about_self("has", &format!("one or more {kind} counters on it")),
                about_self("has", &format!("{kind} counters on it")),
            ]
            .concat()
        }),
        Pred::CounterCount { kind, op, to } => counter_count(kind_text(kind), *op, *to),
        Pred::Compare {
            stat: StatKind::Power,
            op: Cmp::Ge,
            to: Amount::Fixed(number),
        } => vec![
            format!("~'s power is {number} or greater"),
            format!("its power is {number} or greater"),
        ],
        Pred::HasAttached(Selector(kinds)) => {
            attachments(kinds).map_or_default(|word| about_self("is", word))
        }
        Pred::AnyOf(either) => match either.as_slice() {
            [
                Pred::HasAttached(Selector(first)),
                Pred::HasAttached(Selector(second)),
            ] if attachments(first) == Some("enchanted")
                && attachments(second) == Some("equipped") =>
            {
                about_self("is", "enchanted or equipped")
            }
            [
                Pred::AttackedThisTurn,
                Pred::DidThisTurn {
                    event: TallyEvent::Blocked,
                    by: None,
                    to: None,
                    combat: false,
                },
            ] => about_self("attacked", "or blocked this turn"),
            _ => Vec::new(),
        },
        Pred::DidThisTurn {
            event: TallyEvent::Damaged,
            by: None,
            to: Some(Ref::Opponents),
            combat: false,
        } => about_self("dealt", "damage to an opponent this turn"),
        Pred::Not(inner) => self_lacks(inner),
        _ => Vec::new(),
    }
}

/// "~ didn't attack this turn", "it doesn't have first strike", "there are no arrowhead counters on ~".
fn self_lacks(state: &Pred) -> Vec<String> {
    match state {
        Pred::EnteredThisTurn => [
            about_self("didn't", "enter the battlefield this turn"),
            about_self("didn't", "enter this turn"),
        ]
        .concat(),
        Pred::AttackedThisTurn => about_self("didn't", "attack this turn"),
        Pred::Kicked => about_self("wasn't", "kicked"),
        Pred::HasKeyword(keyword) => keyword_text(keyword)
            .map_or_default(|word| about_self("doesn't", &format!("have {word}"))),
        Pred::HasCounter(counter) => kind_text(counter).map_or_default(|kind| {
            [
                about_self(
                    "doesn't",
                    &format!("have {} {kind} counter on it", article(kind)),
                ),
                about_self("has", &format!("no {kind} counters on it")),
                vec![format!("there are no {kind} counters on ~")],
            ]
            .concat()
        }),
        _ => Vec::new(),
    }
}

/// "~ has ten or more luck counters on it", "there are 100 or more tower counters on ~", "~ has fewer than three
/// charge counters on it".
fn counter_count(kind: Option<&str>, op: Cmp, to: u32) -> Vec<String> {
    let Some(kind) = kind else {
        return Vec::new();
    };
    let (fewer, number) = match op {
        Cmp::Ge => (false, to),
        Cmp::Lt => (true, to),
        Cmp::Le => {
            // "two or fewer" beside "fewer than three".
            let at_most = quantity_texts(to).into_iter().flat_map(|words| {
                about_self("has", &format!("{words} or fewer {kind} counters on it"))
            });
            return at_most
                .chain(counter_count(Some(kind), Cmp::Lt, to + 1))
                .collect();
        }
        _ => return Vec::new(),
    };
    quantity_texts(number)
        .into_iter()
        .flat_map(|words| {
            if fewer {
                about_self("has", &format!("fewer than {words} {kind} counters on it"))
            } else {
                [
                    about_self("has", &format!("{words} or more {kind} counters on it")),
                    vec![format!("there are {words} or more {kind} counters on ~")],
                ]
                .concat()
            }
        })
        .collect()
}

/// "enchanted" for Auras, "equipped" for Equipment attached.
fn attachments(kinds: &[Pred]) -> Option<&'static str> {
    match kinds {
        [Pred::Subtype(Subtype(kind))] if kind == "Aura" => Some("enchanted"),
        [Pred::Subtype(Subtype(kind))] if kind == "Equipment" => Some("equipped"),
        _ => None,
    }
}

/// The state of the creature ~ is attached to: "enchanted creature's power is 4 or greater", "enchanted creature is
/// untapped", "enchanted creature is a Wolf or Werewolf".
fn attached_state(state: &Pred) -> Vec<String> {
    let words = match state {
        Pred::Compare {
            stat: StatKind::Power,
            op: Cmp::Ge,
            to: Amount::Fixed(number),
        } => vec![format!("'s power is {number} or greater")],
        Pred::Untapped => vec![" is untapped".to_owned()],
        Pred::AnyOf(kinds) => {
            let names: Option<Vec<&str>> = kinds
                .iter()
                .map(|kind| match kind {
                    Pred::Subtype(Subtype(name)) => Some(name.as_str()),
                    _ => None,
                })
                .collect();
            match names.as_deref() {
                Some([first, second]) => {
                    vec![format!(" is {} {first} or {second}", article(first))]
                }
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    };
    ["enchanted creature", "equipped creature"]
        .iter()
        .flat_map(|subject| words.iter().map(move |rest| format!("{subject}{rest}")))
        .collect()
}

/// "you control the artifact with the highest mana value or tied for the highest mana value": one of the kind with the
/// greatest value among all of them, a tie counting for each.
fn greatest(preds: &[Pred]) -> Option<Vec<String>> {
    let [first, second, third] = preds else {
        return None;
    };
    let mut kind = None;
    let mut most = None;
    let mut yours = false;
    for pred in [first, second, third] {
        match pred {
            Pred::Type(card_type) => kind = Some(*card_type),
            Pred::GreatestAmong { group, stat } => most = Some((group, *stat)),
            Pred::ControlledBy(Ref::You) => yours = true,
            _ => return None,
        }
    }
    let (kind, (group, stat)) = (kind?, most?);
    if !yours || group.0 != [Pred::Type(kind)] {
        return None;
    }
    let one = phrase_text(&Selector(vec![Pred::Type(kind)]), Form::Subject)?;
    let stat = match stat {
        StatKind::ManaValue => "mana value",
        StatKind::Power => "power",
        StatKind::Toughness => "toughness",
        _ => return None,
    };
    let plural = phrase_text(&Selector(vec![Pred::Type(kind)]), Form::All)?;
    let mut texts: Vec<String> = ["greatest", "highest"]
        .iter()
        .map(|most| {
            format!("you control the {one} with the {most} {stat} or tied for the {most} {stat}")
        })
        .collect();
    texts.push(format!(
        "you control {} {one} with the greatest {stat} among {plural} on the battlefield",
        article(&one)
    ));
    Some(texts)
}

/// The kind of a card in your graveyard ("Desert", "creature"): a count of your cards there with no other condition.
fn in_your_graveyard(preds: &[Pred]) -> Option<String> {
    let kind: Vec<Pred> = preds
        .iter()
        .filter(|pred| {
            !matches!(
                pred,
                Pred::In(ZoneKind::Graveyard) | Pred::OwnedBy(Ref::You)
            )
        })
        .cloned()
        .collect();
    (kind.len() + 2 == preds.len() && !kind.is_empty())
        .then(|| phrase_text(&Selector(kind), Form::Subject))
        .flatten()
}

/// One of the kind, plural and singular: "permanents you don't own" for the permanents of another owner.
fn kinds(selector: &Selector) -> Option<(String, String)> {
    if let [Pred::Type(CardType::Creature), Pred::Named(name)] = selector.0.as_slice() {
        return Some((
            format!("creatures named {name}"),
            format!("creature named {name}"),
        ));
    }
    if selector.0 == [Pred::Not(Box::new(Pred::OwnedBy(Ref::You)))] {
        return Some((
            "permanents you don't own".to_owned(),
            "permanent you don't own".to_owned(),
        ));
    }
    Some((
        phrase_text(selector, Form::All)?,
        phrase_text(selector, Form::Subject)?,
    ))
}

/// A player's words as the subject of "control": "you control", "defending player controls".
fn controller(who: &Ref) -> Option<&'static str> {
    Some(match who {
        Ref::You => "you control",
        Ref::Defending => "defending player controls",
        Ref::ActivePlayer => "that player controls",
        _ => return None,
    })
}

/// "defending player controls no Walls", "that player controls a Plains", "you control exactly one creature".
fn controlled(who: &Ref, selector: &Selector, many: Many) -> Vec<String> {
    let (Some(verb), Some((plural, one))) = (controller(who), kinds(selector)) else {
        return Vec::new();
    };
    let a = article(&one);
    match many {
        Many::None => {
            let mut texts = vec![format!("{verb} no {plural}")];
            if *who == Ref::You {
                texts.push(format!("you don't control {a} {one}"));
            }
            texts
        }
        Many::AtLeast(1) => vec![format!("{verb} {a} {one}")],
        Many::Exactly(1) => vec![format!("{verb} exactly one {one}")],
        Many::AtLeast(number) => numbers(number)
            .into_iter()
            .map(|words| format!("{verb} {words} or more {plural}"))
            .collect(),
        Many::Exactly(number) => quantity_texts(number)
            .into_iter()
            .map(|words| format!("{verb} exactly {words} {plural}"))
            .collect(),
    }
}

/// A kind a permanent has whatever happens: its types, colors, name and being a token.
fn plain(pred: &Pred) -> bool {
    match pred {
        Pred::Type(_) | Pred::Subtype(_) | Pred::Color(_) | Pred::Token | Pred::Named(_) => true,
        Pred::Not(inner) => plain(inner),
        Pred::AnyOf(kinds) => kinds.iter().all(plain),
        _ => false,
    }
}

/// The words for a count: "three" and "3", and "thirty" beside "30".
fn numbers(number: u32) -> Vec<String> {
    let mut texts = quantity_texts(number);
    let tens = ["thirty", "forty", "fifty"];
    if let Some(word) = number
        .checked_div(10)
        .filter(|_| number.is_multiple_of(10))
        .and_then(|tens_digit| tens_digit.checked_sub(3))
        .and_then(|at| tens.get(usize::try_from(at).ok()?))
    {
        texts.push((*word).to_owned());
    }
    texts
}

/// "there are seven or more lands on the battlefield", "there are no Zombies on the battlefield".
fn on_battlefield(selector: &Selector, many: Many) -> Vec<String> {
    if selector.0.is_empty() || !selector.0.iter().all(plain) {
        return Vec::new();
    }
    let Some((plural, one)) = kinds(selector) else {
        return Vec::new();
    };
    match many {
        Many::None => vec![
            format!("there are no {plural} on the battlefield"),
            format!("no {plural} are on the battlefield"),
        ],
        Many::AtLeast(1) => vec![format!(
            "there is {} {one} on the battlefield",
            article(&one)
        )],
        Many::AtLeast(number) => quantity_texts(number)
            .into_iter()
            .map(|words| format!("there are {words} or more {plural} on the battlefield"))
            .collect(),
        Many::Exactly(_) => Vec::new(),
    }
}

/// "that player controls more creatures than you": the active player's count against yours, of the same kind.
fn more_than_you(more: &Selector, fewer: &Selector) -> Vec<String> {
    let strip = |selector: &Selector, who: &Ref| {
        let mut rest = selector.0.clone();
        let at = rest
            .iter()
            .position(|pred| *pred == Pred::ControlledBy(who.clone()))?;
        rest.remove(at);
        Some(Selector(rest))
    };
    let (Some(theirs), Some(yours)) = (strip(more, &Ref::ActivePlayer), strip(fewer, &Ref::You))
    else {
        return Vec::new();
    };
    if theirs != yours || theirs.0.is_empty() {
        return Vec::new();
    }
    phrase_text(&theirs, Form::All)
        .map(|plural| format!("that player controls more {plural} than you"))
        .into_iter()
        .collect()
}

/// The events of the turn: spells cast, permanents entered, creatures died, counters put, creatures attacked.
fn tallied(event: TallyEvent, who: &Ref, filter: &[Pred], many: Many) -> Vec<String> {
    let mut rest = filter.to_vec();
    let mut owner = None;
    if let Some(at) = rest
        .iter()
        .position(|pred| matches!(pred, Pred::ControlledBy(_)))
        && let Pred::ControlledBy(held) = rest.remove(at)
    {
        owner = Some(held);
    }
    // A spell cast by a player from a zone is that player's.
    if event == TallyEvent::SpellCast
        && owner.is_none()
        && let Some(Pred::WasCast {
            by: Some(caster), ..
        }) = rest
            .iter()
            .find(|pred| matches!(pred, Pred::WasCast { by: Some(_), .. }))
    {
        owner = Some(caster.clone());
    }
    // The events of one player are theirs or the objects they controlled, not both.
    let player = match (who, owner) {
        (Ref::EachPlayer, held) => held,
        (named, None) => Some(named.clone()),
        _ => return Vec::new(),
    };
    match event {
        TallyEvent::SpellCast => player.map_or_default(|player| cast(&player, &rest, many)),
        TallyEvent::Entered => player.map_or_default(|player| entered(&player, &rest, many)),
        TallyEvent::Died => died(player.as_ref(), &rest, many),
        TallyEvent::CountersPut => counters_put(player.as_ref(), &rest, many),
        TallyEvent::Attacked if rest.is_empty() && player.is_none() && many == Many::None => {
            vec!["no creatures attacked this turn".to_owned()]
        }
        _ => Vec::new(),
    }
}

/// "you've cast a noncreature spell this turn", "you haven't cast a spell from your hand this turn", "that player
/// didn't cast a creature spell this turn", "you've cast two or more spells this turn".
fn cast(player: &Ref, rest: &[Pred], many: Many) -> Vec<String> {
    let (subject, perfect, negative) = match player {
        Ref::You => ("you", "you've", "you haven't"),
        Ref::ActivePlayer => ("that player", "that player has", "that player hasn't"),
        _ => return Vec::new(),
    };
    let from_hand = [
        Pred::WasCast {
            by: Some(Ref::You),
            from: Some(ZoneKind::Hand),
        },
        Pred::OwnedBy(Ref::You),
    ];
    let spell = if *player == Ref::You
        && (rest == from_hand || rest == [from_hand[1].clone(), from_hand[0].clone()])
    {
        "a spell from your hand".to_owned()
    } else {
        let Some(written) = pattern_text(&TriggerPattern::SpellCast {
            what: Selector(rest.to_vec()),
            by: Ref::You,
        }) else {
            return Vec::new();
        };
        let Some(spell) = written.strip_prefix("Whenever you cast ") else {
            return Vec::new();
        };
        spell.to_owned()
    };
    match many {
        Many::None => vec![
            format!("{subject} didn't cast {spell} this turn"),
            format!("{negative} cast {spell} this turn"),
        ],
        Many::AtLeast(1) => vec![
            format!("{perfect} cast {spell} this turn"),
            format!("{subject} cast {spell} this turn"),
        ],
        Many::AtLeast(number) if rest.is_empty() => quantity_texts(number)
            .into_iter()
            .map(|words| format!("{perfect} cast {words} or more spells this turn"))
            .collect(),
        _ => Vec::new(),
    }
}

/// Whose control a permanent entered under: "your", "an opponent's".
fn under(player: &Ref) -> Option<&'static str> {
    Some(match player {
        Ref::You => "your",
        Ref::Opponents => "an opponent's",
        _ => return None,
    })
}

/// "two or more nonland permanents entered the battlefield under your control this turn", "another creature entered the
/// battlefield under your control this turn".
fn entered(player: &Ref, rest: &[Pred], many: Many) -> Vec<String> {
    let Some(whose) = under(player) else {
        return Vec::new();
    };
    let other = rest.contains(&Pred::Other);
    let kind: Vec<Pred> = rest
        .iter()
        .filter(|pred| **pred != Pred::Other)
        .cloned()
        .collect();
    let Some((plural, one)) = kinds(&Selector(kind)) else {
        return Vec::new();
    };
    let tail = format!("the battlefield under {whose} control this turn");
    match many {
        Many::AtLeast(1) if other => vec![format!("another {one} entered {tail}")],
        // "you had a land enter the battlefield under your control this turn" (Groundswell) says the same (cp8).
        Many::AtLeast(1) if whose == "your" => vec![
            format!("{} {one} entered {tail}", article(&one)),
            format!("you had {} {one} enter {tail}", article(&one)),
        ],
        Many::AtLeast(1) => vec![format!("{} {one} entered {tail}", article(&one))],
        Many::AtLeast(number) if !other => quantity_texts(number)
            .into_iter()
            .map(|words| format!("{words} or more {plural} entered {tail}"))
            .collect(),
        _ => Vec::new(),
    }
}

/// "a creature died under your control this turn", "no creatures died this turn", "an artifact or creature was put
/// into a graveyard from the battlefield this turn".
fn died(player: Option<&Ref>, rest: &[Pred], many: Many) -> Vec<String> {
    let whose = match player {
        None => String::new(),
        Some(Ref::You) => " under your control".to_owned(),
        Some(_) => return Vec::new(),
    };
    let Some((plural, one)) = kinds(&Selector(rest.to_vec())) else {
        return Vec::new();
    };
    // Only a creature dies (CR 700.4); another permanent is put into a graveyard from the battlefield.
    if rest.contains(&Pred::Type(CardType::Creature)) {
        match many {
            Many::None => vec![format!("no {plural} died{whose} this turn")],
            Many::AtLeast(1) => vec![format!("{} {one} died{whose} this turn", article(&one))],
            Many::AtLeast(number) => quantity_texts(number)
                .into_iter()
                .map(|words| format!("{words} or more {plural} died{whose} this turn"))
                .collect(),
            Many::Exactly(_) => Vec::new(),
        }
    } else if many == Many::AtLeast(1) && player.is_none() {
        vec![format!(
            "{} {one} was put into a graveyard from the battlefield this turn",
            article(&one)
        )]
    } else {
        Vec::new()
    }
}

/// "you put a counter on a creature this turn", "a counter was put on ~ this turn".
fn counters_put(player: Option<&Ref>, rest: &[Pred], many: Many) -> Vec<String> {
    if many != Many::AtLeast(1) {
        return Vec::new();
    }
    match (player, rest) {
        (None, [Pred::This]) => vec!["a counter was put on ~ this turn".to_owned()],
        (Some(Ref::You), kind) if !kind.is_empty() => {
            phrase_text(&Selector(kind.to_vec()), Form::Subject)
                .map(|one| format!("you put a counter on {} {one} this turn", article(&one)))
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}
