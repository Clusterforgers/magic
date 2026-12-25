//! Cards revealed or exiled from the top of a library until one is right, and where they go, as one passage in the place
//! of a plain step of the same player ("target player mills nineteen cards"), so every event, condition and step around
//! it reads as it does anywhere else: "Target player reveals cards from the top of their library until they reveal a land
//! card, then puts those cards into their graveyard."
//!
//! - All cards revealed go to the graveyard, or the card found goes onto the battlefield or to the hand and the rest are
//!   shuffled in, put on the bottom or into the graveyard.
//! - Cards are exiled until one is right, and the player or you may cast that card for nothing or this turn.
//!
//! An ability that names one of the cards after the passage has no words here, nor has one whose later text says "it" or
//! "that card": the plain step would hide which card is meant.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::amounts::count_word;
use super::library::filter_text;
use super::triggers::article;
use crate::ability::Ability;
use crate::effect::{Destination, Effect, Order, Place};
use crate::modify::{Duration, GameRule};
use crate::refs::{Pred, Ref, Selector};
use crate::value::Amount;
use mtg_core::card::CardType;

/// The cards of the plain step, and its words.
const PLAIN: (u32, &str) = (19, "nineteen cards");

/// The words after the passage that could mean one of its cards.
const UNCLEAR: [&str; 9] = [
    "it",
    "its",
    "it's",
    "them",
    "those",
    "card",
    "cards",
    "creature",
    "permanent",
];

/// The passage: whose library, what is done until what is found, and what follows.
struct Passage {
    who: Ref,
    /// "reveal" or "exile".
    verb: &'static str,
    /// The card or cards that end it: "a land card", "four land cards".
    ending: String,
    /// The cards found, when they are several: "nonland cards".
    several: Option<String>,
    tail: Tail,
    /// The names it binds.
    names: Vec<String>,
    /// The steps it covers.
    used: usize,
}

/// Where the cards go.
enum Tail {
    /// The cards stay exiled.
    Stay,
    /// Every card revealed is put into the graveyard.
    Grave,
    /// The card found goes to a place, and the rest to another.
    Found(&'static str, Rest),
    /// You may put the card found onto the battlefield, and shuffle either way.
    MayPut,
    /// The player may cast the card for nothing.
    Cast { by_you: bool },
    /// You may cast the card this turn.
    ThisTurn,
}

/// Where the cards that were not found go.
#[derive(Clone, Copy)]
enum Rest {
    Shuffled,
    Bottom(&'static str),
    Grave,
}

/// Adds the wordings of an ability with one such passage.
pub(super) fn clread13_until(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ok(mut value) = serde_json::to_value(ability) else {
        return;
    };
    let whole = value.to_string();
    if whole.matches("\"RevealUntil\"").count() + whole.matches("\"ExileUntil\"").count() != 1 {
        return;
    }
    let Some(passage) = exchanged(&mut value) else {
        return;
    };
    let after = value.to_string();
    let named = |name: &String| after.contains(&format!("{:?}", name.as_str()));
    if passage.names.iter().any(named)
        || after.contains("\"Mill\"") && after.matches("\"Mill\"").count() > 1
    {
        return;
    }
    let Ok(plain) = serde_json::from_value::<Ability>(value) else {
        return;
    };
    for text in written(&plain) {
        for said in passage.said(&text) {
            if !texts.contains(&said) {
                texts.push(said);
            }
        }
    }
}

/// Puts the plain step in the place of the passage, which is returned.
fn exchanged(value: &mut Value) -> Option<Passage> {
    match value {
        Value::Array(list) => {
            let at = list.iter().position(|step| {
                step.get("RevealUntil").is_some() || step.get("ExileUntil").is_some()
            });
            let Some(at) = at else {
                return list.iter_mut().find_map(exchanged);
            };
            let steps: Vec<Effect> = list[at..]
                .iter()
                .map(|step| serde_json::from_value(step.clone()))
                .collect::<Result<_, _>>()
                .ok()?;
            let passage = passage(&steps)?;
            let who = serde_json::to_value(&passage.who).ok()?;
            let plain = json!({ "Mill": { "who": who, "count": PLAIN.0 } });
            list.splice(at..at + passage.used, [plain]);
            Some(passage)
        }
        Value::Object(map) => map.values_mut().find_map(exchanged),
        _ => None,
    }
}

/// The passage the steps begin with.
fn passage(steps: &[Effect]) -> Option<Passage> {
    let (first, after) = steps.split_first()?;
    match first {
        Effect::RevealUntil {
            who,
            filter,
            count,
            most: None,
            bind,
            revealed_as,
        } => {
            let several = if count.is_one() {
                None
            } else {
                Some(filter_text(filter, true)?)
            };
            let ending = ending(filter, count)?;
            let mut names = vec![bind.clone(), revealed_as.clone()];
            let (verb, tail, used) = if let Some(card) = exiled(after, bind, revealed_as) {
                let (tail, used) = cast(&after[2..], &card, who, filter);
                names.push(card);
                ("exile", tail, 2 + used)
            } else {
                let (tail, used) = placed(after, bind, revealed_as, who)?;
                ("reveal", tail, used)
            };
            (verb == "reveal" || several.is_none()).then_some(())?;
            Some(Passage {
                who: who.clone(),
                verb,
                ending,
                several,
                tail,
                names,
                used: 1 + used,
            })
        }
        Effect::ExileUntil {
            who,
            filter,
            total: None,
            r120_count: None,
            bind,
            exiled_as,
        } => {
            let (tail, used) = cast(after, bind, who, filter);
            Some(Passage {
                who: who.clone(),
                verb: "exile",
                ending: ending(filter, &Amount::one())?,
                several: None,
                tail,
                names: vec![bind.clone(), exiled_as.clone()],
                used: 1 + used,
            })
        }
        _ => None,
    }
}

/// "a land card", "four land cards", "X land cards".
fn ending(filter: &Selector, count: &Amount) -> Option<String> {
    if count.is_one() {
        let card = filter_text(filter, false)?;
        return Some(format!("{} {card}", article(&card)));
    }
    let cards = filter_text(filter, true)?;
    match count {
        Amount::X => Some(format!("X {cards}")),
        Amount::Fixed(number) => {
            let number = count_word(u32::try_from(*number).ok()?)?;
            Some(format!("{number} {cards}"))
        }
        _ => None,
    }
}

/// Whether the two steps exile the card found and every card revealed: the name the card has in exile, or
/// the one it was found by.
fn exiled(after: &[Effect], found: &str, all: &str) -> Option<String> {
    let [
        first @ Effect::Exile { bind, .. },
        second @ Effect::Exile { bind: None, .. },
        ..,
    ] = after
    else {
        return None;
    };
    let plain = |step: &Effect, name: &str, bind: Option<&String>| {
        let mut exile = json!({ "Exile": { "what": { "Bound": name } } });
        if let Some(bind) = bind {
            exile["Exile"]["as"] = json!(bind);
        }
        serde_json::to_value(step).ok() == Some(exile)
    };
    (plain(first, found, bind.as_ref()) && plain(second, all, None))
        .then(|| bind.clone().unwrap_or_else(|| found.to_owned()))
}

/// What the player or you may do with the exiled card, and the steps that takes; the cards stay when nothing is said.
fn cast(after: &[Effect], card: &str, who: &Ref, filter: &Selector) -> (Tail, usize) {
    let stay = (Tail::Stay, 0);
    let Some(step) = after.first() else {
        return stay;
    };
    let is = |wanted: &Value| serde_json::to_value(step).ok().as_ref() == Some(wanted);
    if is(&json!({ "CastFromZone": { "what": { "Bound": card }, "free": true } })) {
        return (Tail::Cast { by_you: true }, 1);
    }
    let by = json!({ "CastFromZone": { "who": who, "what": { "Bound": card }, "free": true } });
    if is(&by) {
        return (Tail::Cast { by_you: false }, 1);
    }
    if let Effect::Rule {
        rule: GameRule::MayCast(permission),
        duration: Duration::UntilEndOfTurn,
        ..
    } = step
    {
        let plain = json!({ "from": "Exile", "only": { "Bound": card } });
        let mut said = serde_json::to_value(permission).unwrap_or_default();
        let lands = [Pred::Not(Box::new(Pred::Type(CardType::Land)))];
        // The card found is the only one, so the kind it was sought by says nothing more.
        if (permission.what == *filter
            || permission.what.0 == lands && filter.0.contains(&lands[0]))
            && let Some(said) = said.as_object_mut()
        {
            said.remove("what");
        }
        if said == plain {
            return (Tail::ThisTurn, 1);
        }
    }
    stay
}

/// Where the cards revealed go, and the steps that takes.
fn placed(after: &[Effect], found: &str, all: &str, who: &Ref) -> Option<(Tail, usize)> {
    if let Some(Destination::Graveyard) = moved(after.first()?, all) {
        return Some((Tail::Grave, 1));
    }
    if let [
        Effect::May {
            who: Ref::You,
            effects,
            bind: None,
        },
        rest,
        ..,
    ] = after
        && let [put] = effects.as_slice()
        && serde_json::to_value(moved(put, found)?).ok()? == json!({ "Battlefield": {} })
        && *who == Ref::You
    {
        let bottom = matches!(
            moved(rest, all),
            Some(Destination::Library {
                place: Place::Bottom,
                ..
            })
        );
        let used = if bottom { 3 } else { 2 };
        shuffles(after.get(used - 1)?, who).then_some(())?;
        return Some((Tail::MayPut, used));
    }
    let to = match moved(after.first()?, found)? {
        Destination::Hand => "into {their} hand",
        battlefield if serde_json::to_value(battlefield).ok()? == json!({ "Battlefield": {} }) => {
            "onto the battlefield"
        }
        _ => return None,
    };
    let rest = after.get(1).and_then(|step| moved(step, all));
    let (rest, used) = match rest {
        Some(Destination::Graveyard) => (Rest::Grave, 2),
        Some(Destination::Library {
            place: Place::Bottom,
            order,
        }) => {
            if after.get(2).is_some_and(|step| shuffles(step, who)) {
                (Rest::Shuffled, 3)
            } else {
                let order = match order {
                    Some(Order::Random) => "in a random order",
                    _ => "in any order",
                };
                (Rest::Bottom(order), 2)
            }
        }
        None if after.get(1).is_some_and(|step| shuffles(step, who)) => (Rest::Shuffled, 2),
        _ => return None,
    };
    Some((Tail::Found(to, rest), used))
}

/// Where the step moves the cards of the name, if it does nothing else.
fn moved<'a>(step: &'a Effect, name: &str) -> Option<&'a Destination> {
    match step {
        Effect::Move {
            what: Ref::Bound(what),
            to,
            bind: None,
        } if what == name => Some(to),
        _ => None,
    }
}

fn shuffles(step: &Effect, who: &Ref) -> bool {
    matches!(step, Effect::Shuffle { who: by } if by == who)
}

impl Passage {
    /// The text of the ability with the passage in the place of the plain step, in each of its wordings.
    fn said(&self, text: &str) -> Vec<String> {
        let one = |verb: &str| {
            let step = format!("{verb} {}", PLAIN.1);
            (text.matches(&step).count() == 1)
                .then(|| text.cut_once(&step))
                .flatten()
        };
        // "mills" is a player other than you, "Mill" and "mill" you, or a player who already did something else.
        let (before, after, other, capital) = if let Some((before, after)) = one("mills") {
            (before, after, true, false)
        } else if let Some((before, after)) = one("Mill") {
            (before, after, false, true)
        } else if let Some((before, after)) = one("mill") {
            (before, after, false, false)
        } else {
            return Vec::new();
        };
        if other == (self.who == Ref::You) || !clear(after) {
            return Vec::new();
        }
        let each = matches!(self.who, Ref::Opponents | Ref::EachPlayer)
            || before.contains("each opponent")
            || before.contains("ach player")
            || before.contains("Each opponent");
        let whole = after == ".";
        let voice = Voice { other, each };
        self.passages(&voice)
            .into_iter()
            // A sentence of its own ends what is said of the player, so nothing may be joined to it.
            .filter(|said| whole || !said.contains(". ") || after.starts_with(". "))
            .map(|said| {
                let said = if capital { upper(&said) } else { said };
                format!("{before}{said}{after}")
            })
            .collect()
    }

    fn passages(&self, voice: &Voice) -> Vec<String> {
        let (s, they, their) = if voice.other {
            ("s", "they", "their")
        } else {
            ("", "you", "your")
        };
        let verb = self.verb;
        let head = format!("{verb}{s} cards from the top of {their} library until");
        let is = if self.several.is_some() { "are" } else { "is" };
        let heads = [
            format!("{head} {they} {verb} {}", self.ending),
            format!("{head} {} {is} {verb}ed", self.ending).swap_all("exileed", "exiled"),
        ];
        let tails = self.tails(voice, s, their);
        heads
            .iter()
            .flat_map(|head| tails.iter().map(move |tail| format!("{head}{tail}")))
            .collect()
    }

    /// What follows the head, with the comma or period before it.
    fn tails(&self, voice: &Voice, s: &str, their: &str) -> Vec<String> {
        match &self.tail {
            Tail::Stay => vec![String::new()],
            Tail::Grave => {
                let cards = [
                    "those cards",
                    "all cards revealed this way",
                    "the revealed cards",
                ];
                let puts = voice.joined(&["put"]);
                puts.iter()
                    .flat_map(|put| {
                        cards.map(|cards| format!("{put} {cards} into {their} graveyard"))
                    })
                    .collect()
            }
            Tail::Found(to, rest) => {
                let those = match &self.several {
                    None => vec!["that card".to_owned()],
                    Some(cards) => vec![
                        "those cards".to_owned(),
                        format!("those {cards}"),
                        format!("the {cards} revealed this way"),
                        format!("all {cards} revealed this way"),
                    ],
                };
                let to = to.swap_all("{their}", their);
                let rests: Vec<String> = match rest {
                    Rest::Shuffled => vec![
                        format!(", then shuffle{s} the rest into {their} library"),
                        format!(
                            ", then shuffle{s} the rest of the revealed cards into {their} library"
                        ),
                        format!(
                            ", then shuffle{s} all other cards revealed this way into {their} library"
                        ),
                        format!(", then shuffle{s}"),
                    ],
                    Rest::Bottom(order) => {
                        let end = format!("on the bottom of {their} library {order}");
                        vec![
                            format!(" and the rest {end}"),
                            format!(", then put{s} the rest {end}"),
                            format!(", then put{s} the rest of the revealed cards {end}"),
                            format!(" and all other cards revealed this way {end}"),
                        ]
                    }
                    Rest::Grave => vec![
                        format!(" and the rest into {their} graveyard"),
                        format!(" and all other cards revealed this way into {their} graveyard"),
                    ],
                };
                voice
                    .joined(&["put"])
                    .iter()
                    .flat_map(|put| {
                        let to = &to;
                        those.iter().map(move |that| format!("{put} {that} {to}"))
                    })
                    .flat_map(|put| rests.iter().map(move |rest| format!("{put}{rest}")))
                    .collect()
            }
            Tail::MayPut => vec![
                ". You may put that card onto the battlefield. Then shuffle".to_owned(),
                ". You may put that card onto the battlefield, then shuffle".to_owned(),
            ],
            Tail::Cast { by_you } => {
                let free = "may cast that card without paying its mana cost";
                if *by_you {
                    vec![format!(". You {free}"), format!(", then you {free}")]
                } else if voice.each {
                    Vec::new()
                } else {
                    vec![
                        format!(". That player {free}"),
                        format!(". They {free}"),
                        format!(", then they {free}"),
                    ]
                }
            }
            Tail::ThisTurn => vec![
                ". You may cast that card this turn".to_owned(),
                ". Until end of turn, you may cast that card".to_owned(),
            ],
        }
    }
}

/// How the player is spoken of.
struct Voice {
    /// A player other than you, in the third person.
    other: bool,
    /// Several players, each for themselves.
    each: bool,
}

impl Voice {
    /// The verb joined to what the player did before, or said of the player again.
    fn joined(&self, verbs: &[&str]) -> Vec<String> {
        let mut found = Vec::new();
        for verb in verbs {
            if !self.other {
                found.extend([format!(", then {verb}"), format!(". {}", upper(verb))]);
                continue;
            }
            found.push(format!(", then {verb}s"));
            found.push(format!(", {verb}s"));
            if !self.each {
                found.extend([
                    format!(". That player {verb}s"),
                    format!(". The player {verb}s"),
                    format!(". They {verb}"),
                ]);
            }
        }
        found
    }
}

/// Whether nothing after the passage could mean one of its cards.
fn clear(after: &str) -> bool {
    !after
        .split(|c: char| !c.is_alphabetic() && c != '\'')
        .any(|word| UNCLEAR.contains(&word.to_lowercase().as_str()))
}

fn upper(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
