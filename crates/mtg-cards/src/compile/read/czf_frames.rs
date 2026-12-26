//! czf: what the frames of an ability ("if ...", "you may ...", "for each ...") ask of the steps inside them: a condition
//! that goes unsaid because the steps do nothing without it, a sentence that still belongs to the frame, a group taken
//! note of before its object is gone, and the names a small wording relies on without saying them.

use serde_json::{Value, json};

use super::clx_names::{plain, someone};
use super::clx_steps::{entry, list, mentions, who};
use super::clx_text::{Doer, Place, Said};
use super::clx_toward::Script;

/// Qualities by which a card is known through another object, which the rules still know once that object is gone.
const THROUGH: [&str; 4] = ["Blocks", "BlockedBy", "AttachedTo", "ExiledWith"];

/// The name, among the amounts bound, for whose library a step searched.
const SEARCHED: &str = "?searched ";

/// The name, among the amounts bound, for what the cards under a name are gathered into.
const PART: &str = "?part ";

/// The field of a step that says how much or how many, when nothing happens at none.
fn measure(step: &Value) -> Option<&Value> {
    let (kind, body) = entry(step)?;
    match kind {
        "LoseLife" | "GainLife" | "DealDamage" => body.get("amount"),
        "Draw" | "Mill" | "CreateToken" | "PutCounters" => body.get("count"),
        "Performed" => body.get("times"),
        _ => None,
    }
}

/// Whether the condition only asks that there is one of those each step counts: at none the steps do nothing.
pub(super) fn idle(condition: &Value, steps: &[Value]) -> bool {
    let one = |body: &Value| body["op"] == "Ge" && body["right"] == json!(1);
    let counted = |sel: &Value| {
        if one(&condition["Compare"]) {
            return condition["Compare"]["left"].get("Count") == Some(sel);
        }
        let asked = &condition["CountOf"];
        let mut parts = vec![
            json!({ "Is": asked["subject"] }),
            super::clx_amounts::any_zone(),
        ];
        parts.extend(list(asked, "selector").iter().cloned());
        one(asked) && !list(asked, "selector").is_empty() && *sel == Value::Array(parts)
    };
    // "The exiled card's owner creates a token": without the card there is no owner.
    let there = &condition["CountOf"];
    let nobody = |step: &Value| {
        one(there)
            && !there["subject"].is_null()
            && step["CreateToken"]["who"]["OwnerOf"] == there["subject"]
            && list(there, "selector")
                .iter()
                .all(|item| list(&there["subject"], "Each").contains(item))
    };
    !steps.is_empty()
        && steps.iter().all(|step| {
            nobody(step)
                || measure(step)
                    .and_then(|amount| amount.get("Count"))
                    .is_some_and(counted)
        })
}

/// Whether the condition is what the target itself must be: "target player who controls more creatures than they do" is
/// asked again as the ability resolves, so the steps need not say it.
pub(super) fn required(condition: &Value, targets: &[Value]) -> bool {
    fn of_target(value: &Value, target: &Value) -> Value {
        match value {
            Value::Object(map) => {
                let changed = map.iter().map(|(key, child)| {
                    let own = matches!(key.as_str(), "ControlledBy" | "OwnedBy") && child == "You";
                    let child = if own {
                        target.clone()
                    } else {
                        of_target(child, target)
                    };
                    (key.clone(), child)
                });
                Value::Object(changed.collect())
            }
            Value::Array(items) => items.iter().map(|item| of_target(item, target)).collect(),
            _ => value.clone(),
        }
    }
    targets.iter().enumerate().any(|(at, spec)| {
        let what = &spec["what"];
        let what = what["ChosenBy"].get("what").unwrap_or(what);
        what["PlayerAmong"]["PlayersWhere"]
            .get("test")
            .is_some_and(|test| of_target(test, &json!({ "Target": at })) == *condition)
    })
}

/// The place with a group that lies by an object the next step may move, known by its qualities from there on.
pub(super) fn held_group(body: &Value, place: &Place) -> Option<Place> {
    let fields = body.as_object()?;
    let sel = body["what"]["Each"].as_array()?;
    let through = sel
        .iter()
        .any(|item| entry(item).is_some_and(|(kind, _)| THROUGH.contains(&kind)));
    if fields.len() != 2 || !through {
        return None;
    }
    let mut on = place.clone();
    let name = body.get("as")?.as_str()?.to_owned();
    on.lets.push((name, body["what"].clone()));
    Some(on)
}

/// Notes that the cards of one name are gathered under another.
pub(super) fn note_part(body: &Value, mut place: Place) -> Place {
    if let (Some(part), Some(whole)) = (body["what"]["Bound"].as_str(), body["as"].as_str()) {
        let whole = json!({ "Bound": whole });
        place.lets.push((format!("{PART}{part}"), whole));
    }
    place
}

/// Notes whose library each of the steps searched.
pub(super) fn note_searched(steps: &[Value], place: &mut Place) {
    for (kind, body) in steps.iter().filter_map(entry) {
        if kind == "Search"
            && let Some(name) = body.get("as").and_then(Value::as_str)
        {
            let of = body.get("of").cloned().unwrap_or_else(|| who(body, "who"));
            place.lets.push((format!("{SEARCHED}{name}"), of));
        }
        // "That player reveals their hand": the cards shown are "revealed this way".
        if kind == "Reveal"
            && place.find(plain(&body["what"]), true).is_none()
            && let Some(name) = body["what"].get("Bound")
            && let Some(hand) = steps.iter().find_map(|step| {
                let bind = step.get("Bind").filter(|bind| bind["as"] == *name)?;
                let sel = list(&bind["what"], "Each");
                (sel.len() == 2 && sel.contains(&json!({ "In": "Hand" })))
                    .then(|| sel.iter().find_map(|item| item.get("OwnedBy")))?
            })
        {
            place.said.push(Said {
                now: vec![body["what"].clone(), json!({ "Hand": hand })],
                was: Vec::new(),
                nouns: vec!["revealed card".to_owned()],
                many: true,
                player: false,
            });
        }
        // A card shown is "revealed this way" whatever it is called after.
        if kind == "Reveal"
            && let Some(at) = place.find(plain(&body["what"]), false)
        {
            let noun = "revealed card".to_owned();
            if !place.said[at].nouns.contains(&noun) {
                place.said[at].nouns.push(noun);
            }
        }
    }
}

/// Whether the next step shuffles the library a step inside the frame searched: it is not done where none was.
pub(super) fn shuffles_searched(next: &Value, known: &[Value], place: &Place) -> bool {
    let Some(("Shuffle", body)) = entry(next) else {
        return false;
    };
    let doer = who(body, "who");
    place.lets.iter().any(|(name, owner)| {
        name.strip_prefix(SEARCHED)
            .is_some_and(|name| *owner == doer && !known.contains(&json!({ "Bound": name })))
    })
}

impl Script<'_> {
    /// The place itself where the words before name what a wording relies on: "said" for a thing none named later shares
    /// a noun with, "done exiled" for the only one a step did that to, "them" for several just named and "hand" for a hand just
    /// shown; "those" and "chosen" have words, "those creatures" and "that color".
    pub(super) fn relied_on(
        &self,
        value: &Value,
        how: &[&str],
        place: &Place,
    ) -> Option<Vec<Place>> {
        let names = || {
            let bound = value.as_str().map(|name| json!({ "Bound": name }));
            let group = value.is_array().then(|| json!({ "Each": value }));
            let all = [Some(plain(value).clone()), bound, group];
            all.into_iter().flatten().collect::<Vec<Value>>()
        };
        let known = match how {
            // Each is called by the first of its nouns.
            ["said"] => names()
                .iter()
                .find_map(|name| place.find(name, true))
                .is_some_and(|at| {
                    let said = &place.said[at];
                    place.said[at + 1..].iter().all(|other| {
                        other.player != said.player || other.nouns.first() != said.nouns.first()
                    })
                }),
            // "One of them": several, the last thing named.
            ["them"] => names()
                .iter()
                .find_map(|name| place.find(name, false))
                .is_some_and(|at| {
                    place.said[at].many && place.said[at + 1..].iter().all(|other| other.player)
                }),
            // "From it": the hand of the player, just shown.
            ["hand"] => place
                .find(&json!({ "Hand": value }), false)
                .is_some_and(|at| place.said[at + 1..].iter().all(|other| other.player)),
            ["done", done] => names()
                .iter()
                .find_map(|name| place.find(name, true))
                .is_some_and(|at| {
                    // The names a loop gathers under this one are the same cards.
                    let name = |said: &Said| said.now.iter().chain(&said.was).cloned().collect();
                    let own: Vec<Value> = name(&place.said[at]);
                    let mut others = place.clone();
                    others.said.retain(|said| {
                        let names: Vec<Value> = name(said);
                        names.iter().any(|one| own.contains(one))
                            || !place.lets.iter().any(|(part, whole)| {
                                let part = part.strip_prefix(PART);
                                let part = part.map(|part| json!({ "Bound": part }));
                                part.is_some_and(|part| names.contains(&part))
                                    && own.contains(whole)
                            })
                    });
                    others
                        .find(&own[0], true)
                        .is_some_and(|at| others.alone(at, done))
                }),
            ["those"] => {
                let sel = value.as_array().or_else(|| value.get("Each")?.as_array())?;
                return Some(self.those_again(sel, "", place));
            }
            // "Each artifact destroyed this way": what it is called.
            ["noun"] => {
                let at = names().iter().find_map(|name| place.find(name, true))?;
                let nouns = place.said[at].nouns.iter();
                return Some(nouns.filter_map(|noun| self.lit(place, noun)).collect());
            }
            ["chosen"] => {
                let name = value.as_str()?;
                return Some(self.chosen_words(name, place));
            }
            _ => return None,
        };
        Some(known.then(|| place.clone()).into_iter().collect())
    }

    /// "Exile it at the beginning of the next end step if it has flying": a condition on the steps of a later trigger,
    /// asked when it comes.
    pub(super) fn later_if(body: &Value) -> Option<(&Value, &[Value])> {
        let [step] = list(body, "effects") else {
            return None;
        };
        let inner = step.get("If")?;
        if Self::fields(inner, &["condition", "then"]).is_none() || body.get("targets").is_some() {
            return None;
        }
        Some((inner.get("condition")?, list(inner, "then")))
    }

    /// "Return it to the battlefield at the beginning of your next upkeep. It gains haste": the time ends the first
    /// sentence of a later trigger, and the next ones are about what the first did.
    pub(super) fn later_split(&self, frame: &Value, body: &Value, place: &Place) -> Vec<Place> {
        let effects = list(body, "effects");
        let mut found = Vec::new();
        if body.get("targets").is_some() {
            return found;
        }
        for first in 1..effects.len() {
            let (head, rest) = effects.split_at(first);
            if !follows_from(head, rest) {
                continue;
            }
            for on in self.around(frame, place, &|on| self.apart(head, on)) {
                if let Some(mut on) = self.lit(&on, ".") {
                    on.doer = None;
                    on.have = false;
                    found.extend(self.apart(rest, &on));
                }
            }
        }
        found
    }

    /// "When ~ becomes untapped or you lose control of ~, exile that creature": a later trigger without an end, whose
    /// event has words of its own.
    pub(super) fn later_event(
        &self,
        body: &Value,
        place: &Place,
        steps: &dyn Fn(&Place) -> Vec<Place>,
    ) -> Vec<Place> {
        if Self::fields(body, &["when", "targets", "effects"]).is_none() {
            return Vec::new();
        }
        // An event of its own words opens the sentence or, as a time, ends it: "add {C} at the beginning of your next ...".
        let ahead = ["", "when"]
            .into_iter()
            .filter_map(|word| self.lit(place, word));
        let mut found: Vec<Place> = ahead
            .flat_map(|on| self.worded("event", &body["when"], &on))
            .filter_map(|on| self.lit(&on, ","))
            .flat_map(|on| steps(&on))
            .collect();
        if body.get("targets").is_none() && self.lit(place, "when").is_none() {
            let ends = self.inside(list(body, "effects"), place);
            let ends = ends
                .iter()
                .filter(|on| self.lit(on, "at the beginning").is_some());
            found.extend(ends.flat_map(|on| self.worded("event", &body["when"], on)));
        }
        found
    }

    /// The steps a player each of whom was just told of does: "each opponent who can't loses 1 life".
    pub(super) fn done_by(&self, who: &Value, steps: &[Value], place: &Place) -> Vec<Place> {
        let said = &self.words[..place.at.min(self.words.len())];
        let last = said.iter().rposition(|word| word == "each");
        let noun = last
            .and_then(|at| said.get(at + 1))
            .map_or("player", String::as_str);
        let mut on = Self::each_told(who, noun, place);
        on.doer = Some(Doer {
            who: loop_name(who),
            bare: said.last().is_some_and(|word| word == "may"),
        });
        self.inside(steps, &on)
    }

    /// The place with the player of a loop named, "that player" from here on.
    pub(super) fn each_told(who: &Value, noun: &str, place: &Place) -> Place {
        place.clone().saying(someone(&loop_name(who), noun, false))
    }

    /// Whether a condition asks about an object in another zone than the one it is known to have gone to.
    pub(super) fn elsewhere(condition: &Value, place: &Place) -> bool {
        let asked = ["CountOf", "Matches"]
            .iter()
            .find_map(|kind| condition.get(kind)?["subject"].get("Arrived"));
        asked.is_some_and(|asked| {
            place
                .zones
                .iter()
                .rev()
                .find(|(known, _)| *known == asked["of"])
                .is_some_and(|(_, zone)| asked["zone"] != *zone)
        })
    }

    /// The steps under a condition said after `place` and ending at `on`: after "if you do" a sentence about what was
    /// done is one of its own.
    pub(super) fn after_done(
        &self,
        condition: &Value,
        then: &[Value],
        place: &Place,
        on: &Place,
    ) -> Vec<Place> {
        let mut known = Self::known(on);
        if Self::did(condition, place) == Some(true) {
            known.retain(|name| {
                let name = name["Bound"].as_str();
                name.is_none_or(|name| !place.did.iter().any(|did| did == name))
            });
        }
        self.held(then, on, Some(known))
    }

    /// "Exile it if it's an instant or sorcery card. You may cast that card this turn": the condition ends the first
    /// sentence, and the next ones are about what the first did.
    pub(super) fn if_then_more(
        &self,
        condition: &Value,
        then: &[Value],
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        for first in 1..then.len() {
            let (head, rest) = then.split_at(first);
            if !follows_from(head, rest) {
                continue;
            }
            for on in self.inside(head, place) {
                let Some(asks) = self.lit(&on, "if") else {
                    continue;
                };
                for on in self.condition(condition, &asks) {
                    if let Some(mut on) = self.lit(&on, ".") {
                        on.doer = None;
                        on.have = false;
                        on.closed = false;
                        found.extend(self.inside(rest, &on));
                    }
                }
            }
        }
        found
    }

    /// "~ deals 5 damage to you unless you sacrifice a creature. If ~ deals damage to you this way, tap it" and
    /// "sacrifice ~ unless you pay {g}. If you pay, ...": what more is done in one of the two cases.
    pub(super) fn unless_and(&self, body: &Value, place: &Place) -> Vec<Place> {
        let (paid, unpaid) = (list(body, "paid"), list(body, "unpaid"));
        let mut found = Vec::new();
        if unpaid.is_empty() || !self.words[place.at..].iter().any(|word| word == "unless") {
            return found;
        }
        let mut frame = body.clone();
        if let Some(fields) = frame.as_object_mut() {
            fields.remove("paid");
        }
        let mut ends: Vec<(Place, &[Value])> = Vec::new();
        if paid.is_empty() {
            let theirs = who(body, "who") != json!("You");
            for first in 1..unpaid.len() {
                let (head, rest) = unpaid.split_at(first);
                frame["unpaid"] = json!(head);
                for on in self.unless(&frame, place) {
                    if follows_from(head, rest) {
                        ends.extend(self.lit(&on, ".").map(|on| (on, rest)));
                    }
                    // "Counter target spell unless its controller pays {X}. If that player doesn't, they ...".
                    for words in [". if they don't ,", ". if that player doesn't ,"] {
                        let on = self.lit(&on, words).filter(|_| theirs);
                        ends.extend(on.map(|on| (on, rest)));
                    }
                }
            }
        } else {
            for on in self.unless(&frame, place) {
                for words in [
                    ". if you pay ,",
                    ". if you do ,",
                    ". if they pay ,",
                    ". if they do ,",
                    ". if that player pays ,",
                    ". if that player does ,",
                ] {
                    let yours = who(body, "who") == json!("You");
                    if yours == words.contains(" you ") {
                        ends.extend(self.lit(&on, words).map(|on| (on, paid)));
                    }
                }
            }
        }
        for (mut on, steps) in ends {
            on.doer = None;
            on.have = false;
            on.closed = false;
            found.extend(self.inside(steps, &on));
        }
        found
    }

    /// An `If` with the case said first that the data has second: "you lose 2 life if ~ isn't saddled. Otherwise, ...".
    pub(super) fn turned(body: &Value) -> Option<Value> {
        let inner = body["condition"].get("Not").cloned();
        let other = match inner {
            Some(inner) => inner,
            None => json!({ "Not": body["condition"] }),
        };
        let then = body.get("otherwise").filter(|steps| **steps != json!([]))?;
        Some(json!({ "condition": other, "then": then, "otherwise": body["then"] }))
    }

    /// The places after ". If you're not the monarch," for the other case of "if you're the monarch, ...".
    pub(super) fn other_said(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let Some(on) = self.lit(place, ". if") else {
            return Vec::new();
        };
        let mut start = on;
        start.doer = None;
        let not = json!({ "Not": condition });
        let mut other = vec![super::cly_whiles::opposite(condition)];
        if other[0] != not {
            other.push(not);
        }
        let ends = other.iter().flat_map(|other| self.condition(other, &start));
        let mut found: Vec<Place> = ends.filter_map(|on| self.lit(&on, ",")).collect();
        // "Draw a card if it has seven or more counters on it. If it doesn't, scry 1".
        let said = self.words[..place.at.min(self.words.len())]
            .rsplit(|word| word == ".")
            .next()
            .unwrap_or_default();
        let about_it = |words: &[String]| match words {
            [first, it, has, ..] if first == "if" && has == "has" => it == "it" || it == "~",
            [first, that, _, has] => first == "if" && that == "that" && has == "has",
            _ => false,
        };
        if said.windows(4).any(about_it) {
            found.extend(self.lit(&start, "it doesn't ,"));
        }
        found
    }
}

/// The player a loop goes over, from the name in a hole.
fn loop_name(who: &Value) -> Value {
    match who.as_str() {
        Some(name) => json!({ "Bound": name }),
        None => who.clone(),
    }
}

/// Whether each of the later steps is about what the first ones made or moved, or about the damage they dealt.
fn follows_from(head: &[Value], rest: &[Value]) -> bool {
    let names: Vec<Value> = head
        .iter()
        .filter_map(entry)
        .filter_map(|(_, body)| body.get("as"))
        .map(|name| json!({ "Bound": name }))
        .collect();
    let deals = head.iter().any(|step| step.get("DealDamage").is_some());
    !rest.is_empty()
        && rest.iter().all(|step| {
            names.iter().any(|name| mentions(step, name))
                || (deals && step["If"]["condition"].to_string().contains("ThisWay"))
        })
}

/// The names of the last of the steps inside a condition or a choice: whether one names anything answers "if you do".
pub(super) fn last_names(steps: &[Value], place: &Place) -> Vec<String> {
    let Some((_, body)) = steps.last().and_then(entry) else {
        return Vec::new();
    };
    let name = body.get("as").and_then(Value::as_str);
    let known = name.filter(|name| {
        let name = json!({ "Bound": name });
        place.find(&name, true).is_some()
    });
    known.map(str::to_owned).into_iter().collect()
}

/// The steps with the names they give numbered in order, so that the same steps under other names are equal.
fn numbered(steps: &[Value]) -> Value {
    fn names(value: &Value, found: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    match child.as_str() {
                        Some(name) if key == "as" || key == "rest_as" => {
                            if !found.iter().any(|known| known == name) {
                                found.push(name.to_owned());
                            }
                        }
                        _ => names(child, found),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| names(item, found)),
            _ => {}
        }
    }
    let mut all = json!(steps);
    let mut found = Vec::new();
    names(&all, &mut found);
    number(&mut all, &found);
    all
}

/// Puts the number of a name where the name stands.
fn number(value: &mut Value, names: &[String]) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                let at = child
                    .as_str()
                    .filter(|_| matches!(key.as_str(), "as" | "rest_as" | "Bound"))
                    .and_then(|name| names.iter().position(|known| known == name));
                match at {
                    Some(at) => *child = json!(format!("#{at}")),
                    None => number(child, names),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| number(item, names)),
        _ => {}
    }
}

/// The most steps "repeat this process once" may stand for.
const AGAIN: usize = 4;

impl Script<'_> {
    /// Steps and the same steps once more under a condition: "... . Then if an opponent controls more lands than you,
    /// repeat this process once."
    pub(super) fn once_more(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        for count in 1..=AGAIN.min(effects.len().saturating_sub(1)) {
            let (first, rest) = effects.split_at(count);
            let Some(body) = rest[0].get("If") else {
                continue;
            };
            let Some(fields) = Self::fields(body, &["condition", "then"]) else {
                continue;
            };
            if numbered(first) != numbered(list(body, "then")) || self.absent("repeat") {
                continue;
            }
            for on in self.steps(first, place) {
                for words in [". then if", ". if"] {
                    let Some(mut start) = self.lit(&on, words) else {
                        continue;
                    };
                    start.doer = None;
                    let ends = self.condition(&fields["condition"], &start);
                    let ends = ends.iter();
                    let ends = ends.filter_map(|on| self.lit(on, ", repeat this process once"));
                    found.extend(ends.map(|on| (count + 1, on)));
                }
            }
        }
        found
    }

    /// Whether the clause does not hold the word.
    fn absent(&self, word: &str) -> bool {
        !self.words.iter().any(|here| here == word)
    }
}

/// The choice of an `If` that does the second of its ways as well where the condition does not hold.
pub(super) fn one_or_other(body: &Value) -> Option<&Value> {
    let [step] = list(body, "then") else {
        return None;
    };
    let way = step.get("Either")?;
    (way.get("second") == body.get("otherwise")).then_some(way)
}

impl Script<'_> {
    /// One way chosen and the other where it was not: "you may put it onto the battlefield. If you don't put the card
    /// onto the battlefield, put it into your hand", with the condition only the first way asks for.
    pub(super) fn may_or(
        &self,
        condition: Option<&Value>,
        way: &Value,
        place: &Place,
    ) -> Vec<Place> {
        if Self::fields(way, &["first", "second"]).is_none() {
            return Vec::new();
        }
        let starts = match condition {
            None => vec![place.clone()],
            Some(condition) => {
                let on = self.lit(place, "if").into_iter();
                let on = on.flat_map(|on| self.condition(condition, &on));
                on.filter_map(|on| self.lit(&on, ",")).collect()
            }
        };
        let mut found = Vec::new();
        for start in starts {
            for on in self.may(
                &json!("You"),
                &Place {
                    doer: None,
                    ..start
                },
            ) {
                for on in self.inside(list(way, "first"), &on) {
                    let mut others: Vec<Place> = Vec::new();
                    if let Some(on) = &self.lit(&on, ".") {
                        others.extend(self.not_put(on));
                        others.extend(self.lit(on, "if you don't ,"));
                    }
                    for mut on in others {
                        on.doer = None;
                        on.have = false;
                        let on = on.other_case(&place.said);
                        found.extend(self.inside(list(way, "second"), &on));
                    }
                }
            }
        }
        found
    }
}
