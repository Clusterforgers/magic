//! rk4: the top cards of a library looked at or revealed, one pick from among them and where the rest go, with the
//! steps before and after them (checker only): "Look at the top five cards of your library. You may reveal a Knight,
//! Aura, Equipment, or legendary artifact card from among them and put it into your hand. Put the rest on the bottom of
//! your library in a random order. If you didn't put a card into your hand this way, you gain 4 life." The words of the
//! cards picked are those of a search for the same cards, the words of a number are those of a draw of as many, and the
//! steps around the look are written alone.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::super::super::amounts::count_word;
use super::super::{capitalize, written_variants};
use super::rr1_lasting::with_steps;
use super::standin::with_effects;
use super::twin_json::lowered;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::Ref;

/// The most wordings taken of a part.
const TAKE: usize = 6;

/// Whose library it is: the words before "library" as it is first named, and later.
struct Library {
    /// "your", "target player's".
    first: &'static str,
    /// "your", "that player's" or "their".
    later: &'static [&'static str],
}

/// What a player takes from among the cards.
struct Pick {
    /// The words of the cards, each way the print says them: "a creature card", "up to two land cards", "one of them".
    phrases: Vec<String>,
    /// Whether the words name what the cards are, so "from among them" follows.
    among: bool,
    /// Whether the player may take none and the words don't say it.
    may: bool,
    /// Whether the cards taken are revealed.
    shown: bool,
    /// How the print names the cards taken.
    pronouns: &'static [&'static str],
}

/// One card taken.
const ONE: &[&str] = &["it", "that card"];

/// Several cards taken.
const SEVERAL: &[&str] = &["them", "those cards", "the revealed cards"];

/// The ability with these steps alone, as a spell without targets.
fn spell(steps: &Value) -> Option<Ability> {
    serde_json::from_value(json!({ "Spell": { "effects": steps } })).ok()
}

/// The bound name, when the value is a reference to one.
pub(super) fn bound(value: &Value) -> Option<&str> {
    let map = value.as_object()?;
    (map.len() == 1).then_some(())?;
    map.get("Bound")?.as_str()
}

/// The number of keys of a JSON object.
pub(super) fn keys(value: &Value) -> usize {
    value.as_object().map_or(0, serde_json::Map::len)
}

/// "look at the top five cards of your library", "reveal the top X cards of your library, where X is ...".
fn looks(count: &Value, library: &str, revealed: bool) -> Vec<String> {
    let verb = if revealed { "reveal" } else { "look at" };
    if *count == json!("X") {
        return vec![format!("{verb} the top X cards of {library} library")];
    }
    if *count == json!("Triggering") {
        return vec![format!(
            "{verb} that many cards from the top of {library} library"
        )];
    }
    if let Some(number) = count.as_u64() {
        return u32::try_from(number)
            .ok()
            .filter(|number| *number > 1)
            .and_then(count_word)
            .map(|word| format!("{verb} the top {word} cards of {library} library"))
            .into_iter()
            .collect();
    }
    let Some(draw) = spell(&json!([{ "Draw": { "count": count } }])) else {
        return Vec::new();
    };
    written_variants(&draw)
        .iter()
        .filter_map(|text| {
            let value = text
                .strip_prefix("Draw X cards, where X is ")?
                .trim_end_matches('.');
            Some(format!(
                "{verb} the top X cards of {library} library, where X is {value}"
            ))
        })
        .take(TAKE)
        .collect()
}

/// The words of the cards of this filter, as a search for them says it.
pub(super) fn searched(filter: &[Value], bounds: &Value) -> Vec<String> {
    let mut search = json!({ "filter": filter, "reveal": true, "as": "found" });
    if *bounds != json!({ "min": 1, "max": 1 }) {
        search["count"] = bounds.clone();
    }
    let steps = json!([
        { "Search": search },
        { "Move": { "what": { "Bound": "found" }, "to": "Hand" } },
        { "Shuffle": {} }
    ]);
    let Some(ability) = spell(&steps) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for text in written_variants(&ability) {
        let phrase = text
            .strip_prefix("Search your library for ")
            .and_then(|rest| rest.cut_once(", reveal "))
            .map(|(phrase, _)| phrase.to_owned());
        if let Some(phrase) = phrase
            && !phrase.contains(". ")
            && !found.contains(&phrase)
        {
            found.push(phrase);
        }
    }
    found.truncate(TAKE);
    found
}

/// The words of the cards a choice takes from among those looked at, bound to `top`.
fn picked(choose: &Value, top: &str) -> Option<Pick> {
    let from = choose.get("from")?;
    let one = json!({ "min": 1, "max": 1 });
    let bounds = choose.get("count").unwrap_or(&one);
    let min = bounds.get("min")?.as_u64()?;
    let max = bounds.get("max")?;
    // A number of cards the rules name: none or more, or as many as asked.
    let most = max.as_u64();
    (min == 0 || most == Some(min)).then_some(())?;
    (max.is_null() || most.is_some_and(|most| most > 0)).then_some(())?;
    let single = most == Some(1);
    let pronouns = if single { ONE } else { SEVERAL };
    if bound(from) == Some(top) {
        let number = match most {
            None => "any number".to_owned(),
            Some(most) => {
                let word = count_word(u32::try_from(most).ok()?)?;
                if min == 0 {
                    format!("up to {word}")
                } else {
                    word.to_owned()
                }
            }
        };
        let of = |number: &str| {
            vec![
                format!("{number} of them"),
                format!("{number} of those cards"),
                number.to_owned(),
            ]
        };
        let mut phrases = of(&number);
        if single && min == 0 {
            // "You may put one of those cards ..."
            phrases.extend(of("one"));
        }
        return Some(Pick {
            phrases,
            among: false,
            may: min == 0,
            shown: false,
            pronouns,
        });
    }
    let list = from.get("Each")?.as_array()?;
    let isit = json!({ "Is": { "Bound": top } });
    let library = json!({ "In": "Library" });
    (list.contains(&isit)).then_some(())?;
    let filter: Vec<Value> = list
        .iter()
        .filter(|pred| **pred != isit && **pred != library)
        .cloned()
        .collect();
    (!filter.is_empty()).then_some(())?;
    let mut phrases = Vec::new();
    if single {
        phrases.extend(searched(&filter, &one));
        if min == 0 {
            let up_to: Vec<String> = phrases
                .iter()
                .filter_map(|phrase| {
                    let noun = phrase
                        .strip_prefix("a ")
                        .or_else(|| phrase.strip_prefix("an "))?;
                    Some(format!("up to one {noun}"))
                })
                .collect();
            phrases.extend(up_to);
        }
    }
    if min == 0 {
        phrases.extend(searched(&filter, bounds));
    }
    // "creature and/or land cards" for several cards that are each one or the other.
    if !single {
        let both: Vec<String> = phrases
            .iter()
            .filter(|phrase| phrase.matches(" or ").count() == 1 && !phrase.contains("less"))
            .map(|phrase| phrase.swap_once(" or ", " and/or "))
            .collect();
        phrases.extend(both);
    }
    (!phrases.is_empty()).then_some(Pick {
        phrases,
        among: true,
        may: min == 0,
        shown: false,
        pronouns,
    })
}

/// One card of each of several kinds, each chosen by a step of its own among what the steps before it left, all revealed
/// or none and all moved to one place: the choices, and the steps with one choice, one reveal and one move for them all.
fn joined_picks(steps: &[Value]) -> Option<(Vec<Value>, Vec<Value>)> {
    let count = steps
        .iter()
        .take_while(|step| step.get("Choose").is_some())
        .count();
    (count > 1).then_some(())?;
    let mut earlier: Vec<Value> = Vec::new();
    let mut picks = Vec::new();
    for step in &steps[..count] {
        let mut pick = step.get("Choose")?.clone();
        (keys(&pick) == 3 && pick["count"] == json!({ "min": 0, "max": 1 })).then_some(())?;
        let list = pick.pointer_mut("/from/Each")?.as_array_mut()?;
        // Every earlier pick is left out, so one card is not taken as two.
        for other in &earlier {
            let at = list.iter().position(|pred| pred == other)?;
            list.remove(at);
        }
        earlier.push(json!({ "Not": { "Is": { "Bound": pick.get("as")? } } }));
        picks.push(pick);
    }
    let name = |pick: &Value| json!({ "Bound": pick["as"] });
    let mut rest = &steps[count..];
    let mut joined = vec![steps[0].clone()];
    if rest.first()?.get("Reveal").is_some() {
        let each = picks
            .iter()
            .map(|pick| json!({ "Reveal": { "what": name(pick) } }));
        rest = rest.strip_prefix(each.collect::<Vec<_>>().as_slice())?;
        joined.push(json!({ "Reveal": { "what": name(&picks[0]) } }));
    }
    let to = rest.first()?.pointer("/Move/to")?;
    // Permanents that enter one after the other are not the print's one entry.
    (*to == json!("Hand")).then_some(())?;
    let each = picks
        .iter()
        .map(|pick| json!({ "Move": { "what": name(pick), "to": to } }));
    let left = rest.strip_prefix(each.collect::<Vec<_>>().as_slice())?;
    joined.push(json!({ "Move": { "what": name(&picks[0]), "to": to } }));
    let bound = picks[1..].iter().map(|pick| name(pick).to_string());
    let after = Value::Array(left.to_vec()).to_string();
    // What follows names none of the picks the joined steps leave out.
    (!bound.into_iter().any(|name| after.contains(&name))).then_some(())?;
    joined.extend_from_slice(left);
    Some((picks, joined))
}

/// "a creature card and/or a land card", "an Angel card, a Demon card, and/or a Dragon card".
fn several(picks: &[Value], top: &str) -> Option<Pick> {
    let mut words = Vec::new();
    for pick in picks {
        let mut one = pick.clone();
        one["count"] = json!({ "min": 1, "max": 1 });
        words.push(picked(&one, top)?.phrases.first()?.clone());
    }
    let (last, first) = words.split_last()?;
    let comma = if first.len() > 1 { "," } else { "" };
    Some(Pick {
        phrases: vec![format!("{}{comma} and/or {last}", first.join(", "))],
        among: true,
        may: true,
        shown: false,
        pronouns: SEVERAL,
    })
}

/// The words of where the taken cards go.
fn taken_to(to: &Value, library: &Library) -> Option<Vec<String>> {
    if *to == json!("Hand") && library.first == "your" {
        return Some(vec!["into your hand".to_owned()]);
    }
    if *to == json!("Graveyard") {
        return Some(
            library
                .later
                .iter()
                .map(|whose| format!("into {whose} graveyard"))
                .collect(),
        );
    }
    if *to == json!({ "Battlefield": {} }) {
        return Some(vec!["onto the battlefield".to_owned()]);
    }
    if *to == json!({ "Battlefield": { "tapped": true } }) {
        return Some(vec!["onto the battlefield tapped".to_owned()]);
    }
    if *to == json!({ "Library": { "place": "Top" } }) {
        return Some(
            library
                .later
                .iter()
                .map(|whose| format!("on top of {whose} library"))
                .collect(),
        );
    }
    None
}

/// The words of where the rest go.
fn rest_to(to: &Value, library: &Library) -> Option<Vec<String>> {
    if *to == json!("Graveyard") {
        return taken_to(to, library);
    }
    let inner = to.get("Library")?;
    (keys(inner) == 2).then_some(())?;
    let order = match inner.get("order")?.as_str()? {
        "Random" => "in a random order",
        "Chosen" => "in any order",
        _ => return None,
    };
    let place = match inner.get("place")?.as_str()? {
        "Bottom" => "on the bottom",
        "Top" => "on top",
        _ => return None,
    };
    let mut found: Vec<String> = library
        .later
        .iter()
        .chain(&["that"][..usize::from(library.first != "your")])
        .map(|whose| format!("{place} of {whose} library {order}"))
        .collect();
    if place == "on the bottom" {
        found.push(format!("{place} {order}"));
    }
    Some(found)
}

/// The sentences of the pick and the rest.
///
/// One card left is "the other", and nothing is said of it when it stays on top.
fn sentences(
    pick: &Pick,
    to: &[String],
    rest: &[String],
    one_left: bool,
    stays: bool,
) -> Vec<String> {
    let among = if pick.among { " from among them" } else { "" };
    let mut takes = Vec::new();
    for phrase in &pick.phrases {
        // "you may" is said once: by the verb, or by "up to" and "any number of".
        let open = phrase.starts_with("up to ") || phrase.starts_with("any number ");
        let mut heads = Vec::new();
        if pick.may {
            heads.push("You may ");
        }
        if !pick.may || open {
            heads.push("");
        }
        for head in heads {
            for place in to {
                let verb = |verb: &str| {
                    if head.is_empty() {
                        capitalize(verb)
                    } else {
                        format!("{head}{verb}")
                    }
                };
                if pick.shown {
                    for pronoun in pick.pronouns {
                        for join in [" and", ", then"] {
                            takes.push(format!(
                                "{} {phrase}{among}{join} put {pronoun} {place}",
                                verb("reveal")
                            ));
                        }
                    }
                } else {
                    takes.push(format!("{} {phrase}{among} {place}", verb("put")));
                }
            }
        }
    }
    let mut found = Vec::new();
    for take in &takes {
        for place in rest {
            for join in [". Put the rest", " and the rest", ". Then put the rest"] {
                found.push(format!("{take}{join} {place}."));
            }
            if one_left {
                found.push(format!("{take} and the other {place}."));
            }
        }
        if one_left && stays {
            found.push(format!("{take}."));
        }
    }
    found
}

/// The steps after the look, the pick and the rest: "If you didn't put a card into your hand this way, draw a card.",
/// or what they say alone; `None` when they name what the look bound.
fn after(
    ability: &Ability,
    steps: &[Value],
    moved: Option<&str>,
    binds: &[&str],
) -> Option<Vec<String>> {
    if steps.is_empty() {
        return Some(vec![String::new()]);
    }
    let none = moved.map(|name| {
        json!({ "CountOf": { "subject": { "Bound": name }, "selector": [], "op": "Eq", "right": 0 } })
    });
    if let ([only], Some(none)) = (steps, &none)
        && let Some(branch) = only.get("If")
        && branch.get("condition") == Some(none)
        && keys(branch) == 2
    {
        return Some(
            alone(ability, branch.get("then")?.as_array()?, binds)?
                .iter()
                .map(|text| {
                    format!(
                        " If you didn't put a card into your hand this way, {}",
                        lowered(text)
                    )
                })
                .collect(),
        );
    }
    let texts = alone(ability, steps, binds)?;
    Some(texts.iter().map(|text| format!(" {text}")).collect())
}

/// The wordings of steps that name nothing the look bound, written as a spell's; every target has to be said there.
pub(super) fn alone(ability: &Ability, steps: &[Value], binds: &[&str]) -> Option<Vec<String>> {
    let text = Value::Array(steps.to_vec()).to_string();
    // What the event binds can't be said without its head.
    let mut names = binds
        .iter()
        .map(|name| json!({ "Bound": name }).to_string());
    if names.any(|name| text.contains(&name)) || text.contains("Triggering") {
        return None;
    }
    let targets = targets_of(ability)?;
    let value = json!({ "Spell": { "targets": targets, "effects": steps } });
    let ability: Ability = serde_json::from_value(value).ok()?;
    let mut texts = written_variants(&ability);
    texts.truncate(TAKE);
    (!texts.is_empty()).then_some(texts)
}

/// The targets of an ability, as JSON.
fn targets_of(ability: &Ability) -> Option<Value> {
    let (Ability::Spell { targets, .. }
    | Ability::Triggered { targets, .. }
    | Ability::Activated { targets, .. }
    | Ability::Loyalty { targets, .. }) = ability
    else {
        return None;
    };
    serde_json::to_value(targets).ok()
}

/// The library looked at, from who looks into whose.
fn library_of(look: &Value, targets: &Value) -> Option<Library> {
    let Some(who) = look.get("who") else {
        return Some(Library {
            first: "your",
            later: &["your"],
        });
    };
    (*who == json!({ "Target": 0 })).then_some(())?;
    let first = match targets.as_array()?.as_slice() {
        [spec] if *spec == json!({ "what": "Player" }) => "target player's",
        [spec] if *spec == json!({ "what": "Opponent" }) => "target opponent's",
        _ => return None,
    };
    Some(Library {
        first,
        later: &["that player's", "their"],
    })
}

/// The sentences from the look on, without a capital at their start.
fn from_look(ability: &Ability, steps: &[Value], targets: &Value) -> Option<Vec<String>> {
    if let Some(found) = super::rk4_top_card::sentences(ability, steps) {
        return Some(found);
    }
    let (look, mut rest) = steps.split_first()?;
    let look = look.get("LookAtTop")?;
    let top = look.get("as")?.as_str()?;
    let known = ["who", "count", "as"];
    look.as_object()?
        .keys()
        .all(|key| known.contains(&key.as_str()))
        .then_some(())?;
    let library = library_of(look, targets)?;
    let theirs = library.first != "your";
    let show = json!({ "Reveal": { "what": { "Bound": top } } });
    let revealed = rest.first() == Some(&show);
    if revealed {
        rest = &rest[1..];
    }
    let heads = looks(
        look.get("count").unwrap_or(&json!(1)),
        library.first,
        revealed,
    );
    let mut found = Vec::new();
    let joined;
    let (moved, mut binds, tail);
    let back = json!({ "Move": { "what": { "Bound": top }, "to": { "Library": { "place": "Top", "order": "Chosen" } } } });
    let body: Vec<String> = if rest.first() == Some(&back) {
        // "..., then put them back in any order."
        (moved, binds, tail) = (None, vec![top], &rest[1..]);
        vec![", then put them back in any order.".to_owned()]
    } else {
        joined = joined_picks(rest);
        let rest = joined.as_ref().map_or(rest, |(_, steps)| steps);
        let (choose, more) = rest.split_first()?;
        let choose = choose.get("Choose")?;
        choose.get("who").is_none().then_some(())?;
        let kept = choose.get("as")?.as_str()?;
        let left = choose.get("rest_as").and_then(Value::as_str);
        let mut pick = match &joined {
            Some((filters, _)) => several(filters, top)?,
            None => picked(choose, top)?,
        };
        let shown = json!({ "Reveal": { "what": { "Bound": kept } } });
        pick.shown = more.first() == Some(&shown);
        let more = &more[usize::from(pick.shown)..];
        let (take, more) = more.split_first()?;
        let (put, more) = more.split_first()?;
        let (take, put) = (take.get("Move")?, put.get("Move")?);
        (bound(take.get("what")?) == Some(kept)).then_some(())?;
        let bind = take.get("as").and_then(Value::as_str);
        (keys(take) == 2 + usize::from(bind.is_some()) && keys(put) == 2).then_some(())?;
        let to = take.get("to")?;
        let others = put.get("what")?;
        // Cards put on top are still of the library: the rest leaves them there. What a choice of one kind left over is
        // not the rest: the cards of another kind were never chosen from.
        let whole = bound(others) == Some(top) && to.get("Library").is_none();
        let named = !pick.among && left.is_some() && bound(others) == left;
        let isnt_kept = *others
            == json!({ "Each": [{ "In": "Library" }, { "Is": { "Bound": top } }, { "Not": { "Is": { "Bound": kept } } }] });
        (whole || named || isnt_kept).then_some(())?;
        moved = bind.filter(|_| *to == json!("Hand"));
        binds = vec![top, kept];
        binds.extend(left);
        binds.extend(bind);
        tail = more;
        let count = look.get("count").and_then(Value::as_u64);
        let taken = choose.get("count").map_or(Some(1), |bounds| {
            let (min, max) = (bounds.get("min")?.as_u64()?, bounds.get("max")?.as_u64()?);
            (min == max).then_some(max)
        });
        // As many as the rules name are taken, which leaves one card, when any card can be.
        let one_left = !pick.among
            && matches!((count, taken), (Some(count), Some(taken)) if count == taken + 1);
        let put = put.get("to")?;
        sentences(
            &pick,
            &taken_to(to, &library)?,
            &rest_to(put, &library)?,
            one_left,
            put.pointer("/Library/place") == Some(&json!("Top")),
        )
        .into_iter()
        .map(|text| format!(". {text}"))
        .collect()
    };
    // The look has said the only target, so nothing after it names one for the first time.
    (tail.is_empty() || !theirs).then_some(())?;
    let tails = after(ability, tail, moved, &binds)?;
    for head in &heads {
        for body in &body {
            for tail in &tails {
                found.push(format!("{head}{body}{tail}"));
            }
        }
    }
    Some(found)
}

/// "You may look at the top five cards of your library. If you do, reveal up to one basic land card from among them, ...":
/// the look and the pick are one choice.
fn of_choice(ability: &Ability, inner: &[Effect]) -> Vec<String> {
    let Ok(Value::Array(steps)) = serde_json::to_value(inner) else {
        return Vec::new();
    };
    from_look(ability, &steps, &json!([]))
        .unwrap_or_default()
        .iter()
        .filter_map(|text| {
            let (look, rest) = text.cut_once(". ")?;
            let sentence = format!("you may {look}. If you do, {}", lowered(rest));
            Some(with_effects(ability, sentence.trim_end_matches('.')))
        })
        .flatten()
        .collect()
}

/// Adds the wordings of a look at the top cards of a library and one pick from among them.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    // Only what no other writer words.
    let (Ability::Spell { targets, effects }
    | Ability::Triggered {
        targets, effects, ..
    }
    | Ability::Activated {
        targets, effects, ..
    }
    | Ability::Loyalty {
        targets, effects, ..
    }) = ability
    else {
        return;
    };
    if let [
        Effect::May {
            who: Ref::You,
            effects: inner,
            ..
        },
    ] = effects.as_slice()
    {
        if targets.is_empty() {
            texts.extend(of_choice(ability, inner));
        }
        return;
    }
    let Some(at) = effects
        .iter()
        .position(|step| matches!(step, Effect::LookAtTop { .. } | Effect::ExileTop { .. }))
    else {
        return;
    };
    let (Ok(Value::Array(steps)), Ok(aimed)) =
        (serde_json::to_value(effects), serde_json::to_value(targets))
    else {
        return;
    };
    let Some(sentences) = from_look(ability, &steps[at..], &aimed) else {
        return;
    };
    // A target is said by the look, by the steps before it or by those after it.
    let named = |steps: &[Value]| {
        let last = targets.len().checked_sub(1);
        last.is_none_or(|last| {
            Value::Array(steps.to_vec())
                .to_string()
                .contains(&json!({ "Target": last }).to_string())
        })
    };
    let mut found = Vec::new();
    if at == 0 {
        if !named(&steps) {
            return;
        }
        for sentence in &sentences {
            found.extend(with_effects(ability, sentence.trim_end_matches('.')));
        }
    } else {
        if !named(&steps[..at]) || steps[at].pointer("/LookAtTop/who").is_some() {
            return;
        }
        let before = with_steps(ability, &effects[..at]);
        for head in written_variants(&before).iter().take(TAKE) {
            for sentence in &sentences {
                found.push(format!("{head} {}", capitalize(sentence)));
            }
        }
    }
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
