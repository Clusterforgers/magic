//! cly: the events of triggers as the print says them: who or what does it ("another creature you control", "one or more
//! Ninjas you control", "enchanted creature"), the verb, and to whom or from where. Two events of one subject share it
//! ("~ enters or attacks").

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The hosts an Aura or Equipment is named by.
const HOSTS: &[&str] = &[
    "enchanted creature",
    "equipped creature",
    "enchanted permanent",
    "enchanted land",
    "enchanted artifact",
    "enchanted planeswalker",
    "fortified land",
];

/// The most events told in one sentence.
const EVENTS: usize = 3;

/// The words of a player who does something, and whether their verbs take an "s".
pub(super) fn doers(who: &Value) -> Vec<(&'static str, bool)> {
    match who.as_str() {
        None if who.is_null() => vec![("a player", true)],
        Some("EachPlayer") => vec![("a player", true)],
        Some("You") => vec![("you", false)],
        Some("Opponents") => vec![("an opponent", true)],
        Some("AttachedPlayer") => vec![("enchanted player", true)],
        Some("OtherPlayers") => vec![("another player", true)],
        Some("Chosen") => vec![("the chosen player", true)],
        _ => Vec::new(),
    }
}

/// Whose zone it is by the owner asked: "your", "an opponent 's", "a".
fn whose_zone(owner: Option<&Value>, many: bool) -> Vec<&'static str> {
    match owner.map(|owner| owner.as_str()) {
        None if many => vec!["a", ""],
        None => vec!["a"],
        Some(Some("You")) => vec!["your"],
        Some(Some("Opponents")) => vec!["an opponent 's"],
        _ => Vec::new(),
    }
}

/// The items of a selector with "not (not A or not B)" as A and B.
pub(super) fn flat(item: &Value) -> Vec<Value> {
    let parts = item
        .get("Not")
        .and_then(|not| not.get("AnyOf")?.as_array())
        .and_then(|all| all.iter().map(|part| part.get("Not").cloned()).collect());
    parts.unwrap_or_else(|| vec![item.clone()])
}

/// Whether the selector is this card and nothing more that an attacker or blocker would not be anyway.
pub(super) fn is_this(sel: &[Value]) -> bool {
    sel.contains(&json!("This"))
        && sel
            .iter()
            .all(|item| item == "This" || *item == json!({ "Type": "Creature" }))
}

/// Whether the selector is what this card is attached to.
pub(super) fn is_host(sel: &[Value]) -> bool {
    let host = |item: &Value| {
        *item == json!({ "Is": "Attached" }) || *item == json!({ "HasAttached": ["This"] })
    };
    sel.iter().any(host)
        && sel
            .iter()
            .all(|item| host(item) || *item == json!({ "Type": "Creature" }))
}

/// The selector without the item under this key, and what it asked there.
pub(super) fn without(sel: &[Value], key: &str) -> (Vec<Value>, Option<Value>) {
    let asked = sel.iter().find_map(|item| item.get(key)).cloned();
    let rest = sel
        .iter()
        .filter(|item| item.get(key).is_none())
        .cloned()
        .collect();
    (rest, asked)
}

/// One way to see an event: what does it, and whether several of it do it together.
pub(super) struct Seen {
    pub(super) who: Vec<Value>,
    pub(super) many: bool,
    /// Other cards than permanents.
    pub(super) cards: bool,
    /// A source of damage.
    pub(super) source: bool,
}

/// The event without one quality of its object, and that quality: "whenever you discard a card, if it has madness".
fn qualities(when: &Value) -> Vec<(Value, Value)> {
    let mut found = Vec::new();
    let Some((
        kind @ ("Discarded" | "SpellCast" | "ZoneChange" | "DealsDamage" | "TurnedFaceUp"),
        body,
    )) = entry(when)
    else {
        return found;
    };
    let key = if kind == "DealsDamage" {
        "source"
    } else {
        "what"
    };
    let what = list(body, key);
    if what.len() > EVENTS + 2 {
        return found;
    }
    for (at, quality) in what.iter().enumerate() {
        let asked = [
            "HasKeywordNamed",
            "HasKeyword",
            "Compare",
            "Type",
            "Subtype",
            "Not",
            "Color",
        ]
        .iter()
        .any(|key| quality.get(key).is_some())
            || quality == "HasAnyCounter";
        // What may change before the ability resolves is asked again then (CR 603.4), so only what stays reads as "if".
        let asked = match kind {
            "DealsDamage" => quality == "EnteredThisTurn",
            "TurnedFaceUp" => quality.get("Type").is_some(),
            _ => asked,
        };
        // Whose it is and where it was are no qualities of it.
        if !asked || quality["Not"].get("ControlledBy").is_some() {
            continue;
        }
        let mut rest = what.to_vec();
        rest.remove(at);
        let mut body = body.clone();
        body[key] = json!(rest);
        found.push((json!({ kind: body }), quality.clone()));
    }
    found
}

impl Script<'_> {
    /// All of these wordings that stand here.
    fn any(&self, place: &Place, words: &[String]) -> Vec<Place> {
        words
            .iter()
            .filter_map(|words| self.lit(place, words))
            .collect()
    }

    /// "Whenever another creature you control enters", "at the beginning of your upkeep", without the comma.
    pub(super) fn event_told(&self, when: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        for on in ["when", "whenever"]
            .iter()
            .filter_map(|word| self.lit(place, word))
        {
            found.extend(self.happens(when, &on));
        }
        if let Some(on) = self.lit(place, "at the beginning of") {
            found.extend(self.step_begins(when, &on));
        }
        found
    }

    /// The places after the event and its comma, with the words that follow the steps and whether the condition was said
    /// with the event ("whenever you cast a spell during your turn"). `frame` is the ability with a stand-in for its steps.
    #[allow(clippy::too_many_lines)]
    pub(super) fn event_heads(
        &self,
        frame: &Value,
        condition: Option<&Value>,
        place: &Place,
    ) -> Vec<(Place, Vec<String>, bool)> {
        let mut found = Vec::new();
        let Some(fields) = Self::fields(frame, &["when", "effects", "from", "limit"]) else {
            return found;
        };
        // Where the card must be follows from the steps or the condition, which say where it is.
        let there: &[&str] = match fields.get("from").map(Value::as_str) {
            None => &[],
            Some(Some("Graveyard")) => &[
                "from your graveyard",
                "in your graveyard",
                "this card from your graveyard",
            ],
            Some(Some("Exile")) => &[
                "is suspended",
                "is exiled",
                "it's exiled",
                "in exile",
                "from exile",
            ],
            Some(Some("Command")) => &["command zone"],
            _ => return found,
        };
        let says = |words: &&str| {
            let words: Vec<&str> = words.split(' ').collect();
            self.words.windows(words.len()).any(|here| here == words)
        };
        if !there.is_empty() && !there.iter().any(says) {
            return found;
        }
        let tail = if let Some(limit) = fields.get("limit") {
            let mut plain = frame.clone();
            if *limit == json!("OncePerTurnDone") {
                plain["effects"] = json!([{ "May": { "effects": [{ "Proliferate": {} }] } }]);
            }
            plain["when"] = json!({ "ZoneChange": { "what": ["This"], "to": "Battlefield" } });
            if let Some(fields) = plain.as_object_mut() {
                fields.remove("from");
            }
            let stood = Self::stood_whole(&json!({ "Triggered": plain }));
            match self.frames(&stood).pop() {
                Some((_, tail)) if !tail.is_empty() => tail,
                _ => return found,
            }
        } else {
            Vec::new()
        };
        for on in self.event_told(&frame["when"], place) {
            if let Some(on) = self.lit(&on, ",") {
                found.push((on, tail.clone(), false));
            }
            if condition.is_none()
                && fields
                    .get("from")
                    .is_some_and(|from| *from == json!("Exile"))
                && let Some(on) = self.lit(&on, "while it's exiled ,")
            {
                found.push((on, tail.clone(), false));
            }
            let Some(condition) = condition else {
                // "If ~ is in your graveyard" is where the ability works from.
                let there = match fields.get("from").and_then(|from| from.as_str()) {
                    Some("Graveyard") => ", if ~ is in your graveyard ,",
                    Some("Exile") => ", if ~ is exiled ,",
                    _ => continue,
                };
                if let Some(on) = self.lit(&on, there) {
                    found.push((on.saying(super::clx_names::this()), tail.clone(), false));
                }
                continue;
            };
            // "While" and "during" are asked as it triggers only, an intervening "if" as it resolves too.
            let at_trigger = condition.get("AtTrigger");
            let bare = at_trigger.unwrap_or(condition);
            let once = at_trigger.is_some();
            let mut ends = Vec::new();
            if once && *bare == json!("YourTurn") {
                ends.extend(self.lit(&on, "during your turn"));
            }
            if *bare == json!({ "Not": "YourTurn" }) {
                let said = if once {
                    "during an opponent 's turn"
                } else {
                    "if it's not your turn"
                };
                ends.extend(self.lit(&on, said));
            }
            let main = json!({ "Any": [{ "Step": "Main1" }, { "Step": "Main2" }] });
            if once && *bare == json!({ "All": ["YourTurn", main] }) {
                ends.extend(self.lit(&on, "during your main phase"));
            }
            if let Some(on) = self.lit(&on, if once { "while" } else { "if" }) {
                ends.extend(self.condition(bare, &on.saying(super::clx_names::this())));
            }
            for on in ends {
                found.extend(self.lit(&on, ",").map(|on| (on, tail.clone(), true)));
            }
        }
        if let Some(asked) = condition.and_then(|condition| condition.get("AtTrigger")) {
            for on in self.event_with(&frame["when"], asked, place) {
                let from = fields
                    .get("from")
                    .is_some_and(|from| *from == json!("Exile"));
                let on = if from {
                    self.lit(&on, "while it's exiled")
                } else {
                    Some(on)
                };
                let on = on.and_then(|on| self.lit(&on, ","));
                found.extend(on.map(|on| (on, tail.clone(), true)));
            }
        }
        if condition.is_none() {
            for on in self.came_from(&frame["when"], place) {
                found.extend(self.lit(&on, ",").map(|on| (on, tail.clone(), false)));
            }
            for (event, quality) in qualities(&frame["when"]) {
                let subject = if event.get("DealsDamage").is_some() {
                    "Dealer"
                } else {
                    "Triggering"
                };
                let asked = json!({ "Matches": { "subject": subject, "selector": [quality] } });
                let named = Self::event(&event);
                for mut on in self.event_told(&event, place) {
                    on.said.extend(named.iter().cloned());
                    if let Some(on) = self.lit(&on, ", if") {
                        for on in self.condition(&asked, &on) {
                            found.extend(self.lit(&on, ",").map(|on| (on, tail.clone(), false)));
                        }
                    }
                }
            }
        }
        found
    }

    /// The step a trigger waits for, after "at the beginning of".
    fn step_begins(&self, when: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some([one, two]) = when
            .get("AnyOf")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        {
            let main = |event: &Value, step: &str| {
                event.get("StepBegins") == Some(&json!({ "step": step, "whose": "You" }))
            };
            if main(one, "Main1") && main(two, "Main2") {
                found.extend(self.lit(place, "each of your main phases"));
            }
            return found;
        }
        let Some(event) = when.get("StepBegins") else {
            return found;
        };
        if Self::fields(event, &["step", "whose"]).is_none() {
            return found;
        }
        let whose = event.get("whose").unwrap_or(&Value::Null);
        let steps: &[&str] = match event["step"].as_str() {
            Some("Upkeep") => &["upkeep"],
            Some("End") => &["end step"],
            Some("Draw") => &["draw step"],
            Some("Main1") => &["precombat main phase", "first main phase"],
            Some("Main2") => &["postcombat main phase"],
            Some("SecondMain") => &["second main phase"],
            Some("BeginCombat") => {
                let words: &[&str] = match whose.as_str() {
                    None if whose.is_null() => &["each combat", "combat on each player 's turn"],
                    Some("EachPlayer") => &["each combat", "combat on each player 's turn"],
                    Some("You") => &["combat on your turn"],
                    Some("Opponents") => &["combat on each opponent 's turn"],
                    Some("AttachedPlayer") => &["combat on enchanted player 's turn"],
                    _ => &[],
                };
                found.extend(words.iter().filter_map(|words| self.lit(place, words)));
                return found;
            }
            _ => return found,
        };
        let mut heads: Vec<String> = Vec::new();
        match whose.as_str() {
            Some("You") => heads.push("your".into()),
            Some("Opponents") => heads.push("each opponent 's".into()),
            Some("AttachedPlayer") => {
                heads.push("enchanted player 's".into());
                heads.push("each of enchanted player 's".into());
            }
            Some("Chosen") => heads.push("the chosen player 's".into()),
            Some("EachPlayer") => heads.extend(["each".into(), "each player 's".into()]),
            None if whose.is_null() => heads.extend(["each".into(), "each player 's".into()]),
            _ if *whose == json!({ "ControllerOf": "Attached" }) => {
                heads.extend(HOSTS.iter().map(|host| format!("{host} 's controller 's")));
                for step in steps {
                    for host in HOSTS {
                        found.extend(
                            self.lit(place, &format!("the {step} of {host} 's controller")),
                        );
                    }
                }
            }
            _ => {}
        }
        for head in &heads {
            for step in steps {
                found.extend(self.lit(place, &format!("{head} {step}")));
            }
        }
        found
    }

    /// The places after what happens, one event or several.
    pub(super) fn happens(&self, when: &Value, place: &Place) -> Vec<Place> {
        if !self.work() {
            return Vec::new();
        }
        let mut found = self.worded("event", when, place);
        if let Some(events) = when.get("AnyOf").and_then(Value::as_array) {
            if events.len() <= EVENTS {
                let mut events = events.clone();
                self.either_event(&mut events, 0, None, place, &mut found);
                if let [one, two] = events.as_slice() {
                    found.extend(self.told_as_one(one, two, place));
                }
            }
            return found;
        }
        found.extend(self.player_did(when, place));
        for seen in Self::seen(when) {
            for (on, many) in self.subject(&seen, place) {
                found.extend(self.verbs(when, &seen, many, &on));
            }
        }
        Self::few(&mut found);
        found
    }

    /// Several events in any order: each with its own subject or, after the first, with the one said.
    fn either_event(
        &self,
        events: &mut Vec<Value>,
        at: usize,
        shared: Option<&(Vec<Value>, bool)>,
        place: &Place,
        found: &mut Vec<Place>,
    ) {
        if !self.work() {
            return;
        }
        for next in at..events.len() {
            events.swap(at, next);
            let when = events[at].clone();
            let last = at + 1 == events.len();
            let joints: &[&str] = match (at, last) {
                (0, _) => &[""],
                (_, true) => &[
                    "or",
                    ", or",
                    "or whenever",
                    "or when",
                    "and whenever",
                    "and when",
                ],
                (_, false) => &[","],
            };
            for on in joints.iter().filter_map(|words| self.lit(place, words)) {
                for seen in Self::seen(&when) {
                    let mut after = Vec::new();
                    if let Some((who, many)) = shared
                        && *who == seen.who
                    {
                        // "~ enters and whenever it attacks".
                        let again = self.lit(&on, if *many { "they" } else { "it" });
                        if let Some(again) = again.filter(|_| at > 0) {
                            after.extend(
                                self.verbs(&when, &seen, *many, &again)
                                    .into_iter()
                                    .map(|on| (on, *many)),
                            );
                        }
                        after.extend(
                            self.verbs(&when, &seen, *many, &on)
                                .into_iter()
                                .map(|on| (on, *many)),
                        );
                    }
                    for (on, many) in self.subject(&seen, &on) {
                        after.extend(
                            self.verbs(&when, &seen, many, &on)
                                .into_iter()
                                .map(|on| (on, many)),
                        );
                    }
                    for (on, many) in after {
                        if last {
                            found.push(on);
                        } else {
                            let shared = (seen.who.clone(), many);
                            self.either_event(events, at + 1, Some(&shared), &on, found);
                        }
                    }
                }
                for on in self.player_did(&when, &on) {
                    if last {
                        found.push(on);
                    } else {
                        self.either_event(events, at + 1, None, &on, found);
                    }
                }
            }
            if at == 0
                && let [one, two] = events.as_slice()
            {
                found.extend(self.blocks_or_blocked(one, two, place));
            }
            events.swap(at, next);
        }
        Self::few(found);
    }

    /// "~ blocks or becomes blocked by a creature": a fight with each creature of the kind from either side.
    fn blocks_or_blocked(&self, one: &Value, two: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let (Some(one), Some(two)) = (one.get("BecomesBlocked"), two.get("BecomesBlocked")) else {
            return found;
        };
        let known = |event| Self::fields(event, &["what", "by"]).is_some();
        let whole = |sel: &[Value]| {
            let mut sel = sel.to_vec();
            sel.retain(|item| *item != json!({ "Type": "Creature" }));
            sel
        };
        let (mine, other) = (list(one, "by"), list(one, "what"));
        if !known(one)
            || !known(two)
            || whole(mine) != whole(list(two, "what"))
            || whole(other) != whole(list(two, "by"))
        {
            return found;
        }
        let seen = Seen {
            who: mine.to_vec(),
            many: false,
            cards: false,
            source: false,
        };
        let mut other = whole(other);
        other.insert(0, json!({ "Type": "Creature" }));
        for (on, _) in self.subject(&seen, place) {
            for words in ["blocks or becomes blocked by", "block or become blocked by"] {
                if let Some(on) = self.lit(&on, words) {
                    found.extend(self.a_group(&other, &on));
                }
            }
        }
        found
    }

    /// "A creature", "another Elf you control", "~", "enchanted creature": one object an event is done to.
    pub(super) fn a_group(&self, sel: &[Value], place: &Place) -> Vec<Place> {
        let seen = Seen {
            who: sel.to_vec(),
            many: false,
            cards: false,
            source: false,
        };
        self.subject(&seen, place)
            .into_iter()
            .map(|(on, _)| on)
            .collect()
    }

    /// The words of the group, "card" among them when it is of cards.
    pub(super) fn some(&self, sel: &[Value], many: bool, cards: bool, place: &Place) -> Vec<Place> {
        let mut sel = sel.to_vec();
        if cards {
            // A token is no card.
            sel.retain(|item| *item != json!({ "Not": "Token" }));
            sel.push(json!({ "In": "Pile" }));
        }
        let mut found = Vec::new();
        // "A 1/1 creature".
        if let Some((size, rest)) = super::clz_events::sized(&sel)
            && let Some(on) = self.lit(place, &size)
        {
            found.extend(self.group(&rest, many, &on).into_iter().map(|(on, _)| on));
        }
        for (on, _) in self.group(&sel, many, place) {
            let words = &self.words[place.at..on.at];
            if !cards || words.iter().any(|word| word == "card" || word == "cards") {
                found.push(on);
            }
        }
        found
    }

    /// What an event is of, with whether its verb is a plural's.
    pub(super) fn subject(&self, seen: &Seen, place: &Place) -> Vec<(Place, bool)> {
        let mut found = Vec::new();
        let sel: Vec<Value> = seen.who.iter().flat_map(flat).collect();
        if is_this(&sel) {
            // The name of two is a plural.
            if let Some(on) = self.lit(place, "~") {
                found.push((on.clone(), false));
                found.push((on, true));
            }
            return found;
        }
        if is_host(&sel) {
            found.extend(
                HOSTS
                    .iter()
                    .filter_map(|host| self.lit(place, host))
                    .map(|on| (on, false)),
            );
            return found;
        }
        if let [one] = sel.as_slice()
            && let Some([a, b]) = one
                .get("AnyOf")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
            && (a == "This" || b == "This")
        {
            let other = if a == "This" { b } else { a };
            let mut other = flat(other);
            if let Some(on) = self.lit(place, "~ or") {
                if is_host(&other) {
                    let seen = Seen {
                        who: other,
                        many: false,
                        cards: seen.cards,
                        source: false,
                    };
                    return self.subject(&seen, &on);
                }
                other.retain(|item| item != "Other");
                for on in ["another", "a", "an"]
                    .iter()
                    .filter_map(|word| self.lit(&on, word))
                {
                    let ends = self.some(&other, false, seen.cards, &on);
                    found.extend(ends.into_iter().map(|on| (on, false)));
                }
            }
            return found;
        }
        if let Some(both) = super::clz_events::this_or_another(&sel)
            && let Some(on) = self.lit(place, "~ or another")
        {
            let ends = self.some(&both, false, seen.cards, &on);
            found.extend(ends.into_iter().map(|on| (on, false)));
        }
        // "A source an opponent controls": of damage the source may be anything.
        if seen.source
            && sel.is_empty()
            && let Some(on) = self.lit(place, "a source")
        {
            found.push((on, false));
        }
        if seen.source && !sel.is_empty() && !seen.many {
            let ends = self.a_source(&sel, place);
            found.extend(ends.into_iter().map(|on| (on, false)));
        }
        let mut sel = sel;
        let other = sel.iter().position(|item| item == "Other");
        // "A creature other than ~".
        if other.is_some() && !seen.many {
            for on in ["a", "an"]
                .iter()
                .filter_map(|words| self.lit(place, words))
            {
                let ends = self.some(&sel, false, seen.cards, &on);
                found.extend(ends.into_iter().map(|on| (on, false)));
            }
        }
        if let Some(at) = other {
            sel.remove(at);
        }
        let articles: &[&str] = match (seen.many, other.is_some()) {
            (true, true) => &["one or more other"],
            (true, false) => &["one or more"],
            (false, true) => &["another"],
            (false, false) => &["a", "an"],
        };
        for on in articles.iter().filter_map(|words| self.lit(place, words)) {
            let ends = self.some(&sel, seen.many, seen.cards, &on);
            found.extend(ends.into_iter().map(|on| (on, seen.many)));
        }
        found
    }

    /// The ways to see an event of objects.
    #[expect(clippy::too_many_lines, reason = "one case after the other")]
    fn seen(when: &Value) -> Vec<Seen> {
        let Some((kind, body)) = entry(when) else {
            return Vec::new();
        };
        let (kind, body, many) = match entry(body) {
            Some((kind, body)) if when.get("Batch").is_some() => (kind, body, true),
            _ => (kind, body, false),
        };
        let one = |who: &[Value], cards| Seen {
            who: who.to_vec(),
            many: many && !is_this(who) && !is_host(who),
            cards,
            source: kind == "DealsDamage",
        };
        let what = list(body, "what");
        match kind {
            "ZoneChange" | "ZoneChangeExcept" => {
                let place = |key| body.get(key) == Some(&json!("Battlefield"));
                let cards = !place("from") && !place("to");
                let to_card = kind == "ZoneChange" && body.get("from").is_none() && !place("to");
                let mut sel = what.to_vec();
                if cards {
                    // Tokens go there too from anywhere, and they are no cards.
                    let named = sel.contains(&json!("This"));
                    if to_card && !named && !sel.contains(&json!({ "Not": "Token" })) {
                        return Vec::new();
                    }
                    sel = without(&sel, "OwnedBy").0;
                } else if place("from") {
                    let mut all = vec![one(&sel, false)];
                    if sel.iter().any(|item| item.get("OwnedBy").is_some()) {
                        all.push(one(&without(&sel, "OwnedBy").0, false));
                    }
                    return all;
                } else if place("to") {
                    let mut all = vec![one(&sel, false)];
                    if ["You", "Opponents"]
                        .iter()
                        .any(|who| sel.contains(&json!({ "ControlledBy": who })))
                    {
                        all.push(one(&without(&sel, "ControlledBy").0, false));
                    }
                    return all;
                }
                vec![one(&sel, cards)]
            }
            "BecomesBlocked" => {
                let mut all = vec![one(what, false)];
                if body.get("once").is_none() && !list(body, "by").is_empty() {
                    all.push(one(list(body, "by"), false));
                }
                all
            }
            "DealsDamage" => {
                let source = list(body, "source");
                if source.is_empty() {
                    let to = list(&body["to"], "Each");
                    return if many && !to.is_empty() {
                        vec![one(to, false)]
                    } else {
                        Vec::new()
                    };
                }
                vec![one(source, false)]
            }
            "Attacks" if what.contains(&json!({ "HasKeyword": "Saddled" })) => {
                let mut bare = what.to_vec();
                bare.retain(|item| item.get("HasKeyword") != Some(&json!("Saddled")));
                vec![one(&bare, false)]
            }
            "Attacks"
            | "AttacksAlone"
            | "AttacksPlayer"
            | "AttacksPlayerOrPlaneswalker"
            | "Blocks"
            | "Unblocked"
            | "Explored"
            | "Connived"
            | "BecomesMonstrous"
            | "BecomesRenowned"
            | "Exploits"
            | "BecomesCrewed"
            | "BecomesSaddled"
            | "Tapped"
            | "Untapped"
            | "PhasedIn"
            | "PhasedOut"
            | "TurnedFaceUp"
            | "BecomesTarget"
            | "TappedForMana" => {
                vec![one(what, false)]
            }
            "GroupAttacks" | "GroupAttacksAt"
                if body.get("at_least").is_none_or(|count| *count == json!(1)) =>
            {
                vec![Seen {
                    who: what.to_vec(),
                    many: true,
                    cards: false,
                    source: false,
                }]
            }
            "Did" if body.get("action") == Some(&json!("Transformed")) => {
                // What it is after goes with the verb.
                let mut all = vec![one(what, false)];
                let held = json!({ "ControlledBy": "You" });
                if what.contains(&held) {
                    all.push(one(&[held], false));
                }
                all
            }
            _ => Vec::new(),
        }
    }

    /// The places after the verb of an event whose subject is said.
    #[allow(clippy::too_many_lines)]
    fn verbs(&self, when: &Value, seen: &Seen, many: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some((mut kind, mut body)) = entry(when) else {
            return found;
        };
        if when.get("Batch").is_some()
            && let Some((inner, event)) = entry(body)
        {
            (kind, body) = (inner, event);
        }
        let known: &[&str] = match kind {
            "ZoneChange" => &["what", "from", "to"],
            "ZoneChangeExcept" => &["what", "except", "to"],
            "AttacksPlayer" | "AttacksPlayerOrPlaneswalker" => &["what", "at"],
            "GroupAttacksAt" => &["what", "at", "at_least", "walkers"],
            "GroupAttacks" => &["what", "at_least"],
            "BecomesBlocked" => &["what", "by", "once"],
            "BecomesTarget" => &["what", "by"],
            "DealsDamage" => &["source", "to", "combat"],
            "Did" => &["action", "what"],
            _ => &["what"],
        };
        if Self::fields(body, known).is_none() {
            return found;
        }
        let verb =
            |one: &str, all: &str, rest: &str| format!("{} {rest}", if many { all } else { one });
        let simple = |one: &str, all: &str| self.lit(place, if many { all } else { one });
        match kind {
            "ZoneChange" | "ZoneChangeExcept" => {
                let words = Self::moves(kind, body, seen, many);
                found.extend(self.any(place, &words));
            }
            "Attacks" => {
                let saddled = json!({ "HasKeyword": "Saddled" });
                let while_so =
                    list(body, "what").contains(&saddled) && !seen.who.contains(&saddled);
                found.extend(if while_so {
                    simple("attacks while saddled", "attack while saddled")
                } else {
                    simple("attacks", "attack")
                });
            }
            "GroupAttacks" => found.extend(simple("attacks", "attack")),
            "AttacksAlone" => found.extend(simple("attacks alone", "attack alone")),
            "Unblocked" => {
                found.extend(simple(
                    "attacks and isn't blocked",
                    "attack and aren't blocked",
                ));
            }
            "AttacksPlayer" | "GroupAttacksAt" | "AttacksPlayerOrPlaneswalker" => {
                let walkers = kind == "AttacksPlayerOrPlaneswalker"
                    || body.get("walkers") == Some(&json!(true));
                for (who, _) in doers(&body["at"]) {
                    let end = match (walkers, who) {
                        (false, _) => String::new(),
                        (true, "you") => " or a planeswalker you control".to_owned(),
                        (true, _) => " or a planeswalker they control".to_owned(),
                    };
                    found.extend(
                        self.lit(place, &verb("attacks", "attack", &format!("{who}{end}"))),
                    );
                }
            }
            "Blocks" => found.extend(simple("blocks", "block")),
            "BecomesBlocked" => {
                let (what, by) = (list(body, "what"), list(body, "by"));
                if seen.who == what {
                    let Some(on) = simple("becomes blocked", "become blocked") else {
                        return found;
                    };
                    if by.is_empty() {
                        found.push(on);
                    } else if let Some(on) = self.lit(&on, "by") {
                        if body.get("once").is_some() {
                            if let Some(on) = self.lit(&on, "one or more") {
                                found.extend(self.some(by, true, false, &on));
                            }
                        } else {
                            found.extend(self.a_group(by, &on));
                        }
                    }
                }
                if seen.who == by && !by.is_empty() {
                    let mut what = what.to_vec();
                    if what.is_empty() {
                        what.push(json!({ "Type": "Creature" }));
                    }
                    if let Some(on) = simple("blocks", "block") {
                        found.extend(self.a_group(&what, &on));
                    }
                }
            }
            "DealsDamage" => {
                let kind = match body.get("combat").map(Value::as_bool) {
                    None => "damage",
                    Some(Some(true)) => "combat damage",
                    Some(_) => "noncombat damage",
                };
                if list(body, "source").is_empty() {
                    found.extend(self.lit(place, &verb("is dealt", "are dealt", kind)));
                    return found;
                }
                let Some(on) = self.lit(place, &verb("deals", "deal", kind)) else {
                    return found;
                };
                let Some(to) = body.get("to") else {
                    found.push(on);
                    return found;
                };
                let Some(on) = self.lit(&on, "to") else {
                    return found;
                };
                for (who, _) in doers(to) {
                    found.extend(self.lit(&on, who));
                }
                if to.get("Each").is_some() {
                    found.extend(self.a_group(list(to, "Each"), &on));
                } else if to.get("Union").is_some() || to == "Defending" {
                    found.extend(self.hurt_to(to, &on));
                }
            }
            "BecomesTarget" => {
                let Some(on) = simple("becomes the target of", "become the target of") else {
                    return found;
                };
                let (rest, by) = without(list(body, "by"), "ControlledBy");
                let used = json!({ "Ability": "Activated" });
                let set_off = json!({ "Ability": "Triggered" });
                let either = |parts: &[&Value]| {
                    let all: &[Value] = match &rest[..] {
                        [one] => list(one, "AnyOf"),
                        _ => &[],
                    };
                    all.len() == parts.len() && parts.iter().all(|part| all.contains(part))
                };
                let what: &[&str] = match rest.as_slice() {
                    [] => &["a spell or ability"],
                    _ if either(&[&json!("Spell"), &used, &set_off]) => &["a spell or ability"],
                    _ if either(&[&used, &set_off]) => &["an ability"],
                    [one] if one == "Spell" => &["a spell"],
                    _ => &[],
                };
                let whose = match by.as_ref().map(|by| by.as_str()) {
                    None => "",
                    Some(Some("You")) => "you control",
                    Some(Some("Opponents")) => "an opponent controls",
                    _ => return found,
                };
                for what in what {
                    found.extend(self.lit(&on, &format!("{what} {whose}")));
                }
            }
            "Explored" => found.extend(simple("explores", "explore")),
            "Connived" => found.extend(simple("connives", "connive")),
            "BecomesMonstrous" => found.extend(simple("becomes monstrous", "become monstrous")),
            "BecomesRenowned" => found.extend(simple("becomes renowned", "become renowned")),
            "BecomesCrewed" => found.extend(simple("becomes crewed", "become crewed")),
            "BecomesSaddled" => found.extend(simple("becomes saddled", "become saddled")),
            "Exploits" => found.extend(simple("exploits a creature", "exploit a creature")),
            "Tapped" => found.extend(simple("becomes tapped", "become tapped")),
            "Untapped" => found.extend(simple("becomes untapped", "become untapped")),
            "PhasedIn" => found.extend(simple("phases in", "phase in")),
            "TurnedFaceUp" => found.extend(simple("is turned face up", "are turned face up")),
            "PhasedOut" => found.extend(simple("phases out", "phase out")),
            "TappedForMana" => found.extend(simple("is tapped for mana", "are tapped for mana")),
            "Did" if is_this(&seen.who) || is_host(&seen.who) => {
                found.extend(simple("transforms", "transform"));
            }
            // "A permanent you control transforms into a Phyrexian": what it is after it did.
            "Did" => {
                let held = json!({ "ControlledBy": "You" });
                let mut into = list(body, "what").to_vec();
                into.retain(|item| *item != held && *item != json!({ "In": "Battlefield" }));
                if seen.who == [held]
                    && !into.is_empty()
                    && let Some(on) = simple("transforms into", "transform into")
                {
                    found.extend(self.a_group(&into, &on));
                }
            }
            _ => {}
        }
        found
    }

    /// The words for a move from zone to zone.
    #[allow(clippy::too_many_lines)]
    fn moves(kind: &str, body: &Value, seen: &Seen, many: bool) -> Vec<String> {
        let zone = |key: &str| body.get(key).and_then(Value::as_str);
        let (is, all) = if many { ("are", "") } else { ("is", "s") };
        // Whose zone it is said of when the subject did not say whose it was.
        let owner = list(body, "what")
            .iter()
            .find_map(|item| item.get("OwnedBy"));
        let told = seen.who.iter().any(|item| item.get("OwnedBy").is_some());
        let whose = whose_zone(owner.filter(|_| !told), many);
        let into = |zone: &str| -> Vec<String> {
            whose
                .iter()
                .map(|whose| match *whose {
                    "" => format!("{is} put into {zone}s"),
                    whose => format!("{is} put into {whose} {zone}"),
                })
                .collect()
        };
        if kind == "ZoneChangeExcept" {
            if (zone("except"), zone("to")) != (Some("Battlefield"), Some("Graveyard")) {
                return Vec::new();
            }
            return into("graveyard")
                .into_iter()
                .map(|words| format!("{words} from anywhere other than the battlefield"))
                .collect();
        }
        let held = json!({ "ControlledBy": "You" });
        let mine = list(body, "what").contains(&held) && !seen.who.contains(&held);
        let theirs = json!({ "ControlledBy": "Opponents" });
        let theirs = list(body, "what").contains(&theirs) && !seen.who.contains(&theirs);
        let leave = if many { "leave" } else { "leaves" };
        match (zone("from"), zone("to")) {
            (None, Some("Battlefield")) if mine => vec![
                format!("enter{all} under your control"),
                format!("enter{all} the battlefield under your control"),
            ],
            (None, Some("Battlefield")) if theirs => vec![
                format!("enter{all} under an opponent 's control"),
                format!("enter{all} the battlefield under an opponent 's control"),
            ],
            (None, Some("Battlefield")) => {
                vec![format!("enter{all}"), format!("enter{all} the battlefield")]
            }
            (Some("Battlefield"), Some("Graveyard")) => {
                let mut words: Vec<String> = into("graveyard")
                    .into_iter()
                    .map(|words| format!("{words} from the battlefield"))
                    .collect();
                if owner.is_none() || told {
                    words.push(if many { "die" } else { "dies" }.to_owned());
                }
                words
            }
            (Some("Battlefield"), None) if owner.is_none() || told => {
                vec![format!("{leave} the battlefield")]
            }
            (Some("Battlefield"), Some("Exile")) if owner.is_none() || told => vec![
                format!("{is} put into exile from the battlefield"),
                format!("{is} exiled from the battlefield"),
            ],
            (Some("Battlefield"), Some("Hand")) => whose
                .iter()
                .map(|whose| match *whose {
                    "a" => format!("{is} returned to a player 's hand"),
                    whose => format!("{is} returned to {whose} hand"),
                })
                .collect(),
            (None, Some("Graveyard")) => into("graveyard")
                .into_iter()
                .map(|words| format!("{words} from anywhere"))
                .collect(),
            (None, Some("Library")) => {
                let mut words: Vec<String> = into("library")
                    .into_iter()
                    .map(|words| format!("{words} from anywhere"))
                    .collect();
                words.retain(|words| !words.contains("librarys"));
                words
            }
            (Some("Library"), Some("Graveyard")) => {
                let from = match owner.map(|owner| owner.as_str()) {
                    None => "a library",
                    Some(Some("You")) => "your library",
                    _ => "their library",
                };
                into("graveyard")
                    .into_iter()
                    .map(|words| format!("{words} from {from}"))
                    .collect()
            }
            (None, Some("Exile")) if owner.is_none() || told => {
                vec![format!("{is} put into exile")]
            }
            (Some("Graveyard"), Some("Exile")) => whose
                .iter()
                .map(|whose| match *whose {
                    "" => format!("{is} put into exile from graveyards"),
                    whose => format!("{is} put into exile from {whose} graveyard"),
                })
                .collect(),
            (Some("Exile"), Some("Battlefield")) => vec![
                format!("enter{all} from exile"),
                format!("enter{all} the battlefield from exile"),
            ],
            (Some("Graveyard"), None) => whose
                .iter()
                .filter(|whose| !whose.is_empty())
                .map(|whose| format!("{leave} {whose} graveyard"))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// What a player does or what is done to a player: "you cast a spell", "an opponent loses life".
    #[allow(clippy::too_many_lines)]
    fn player_did(&self, when: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some((mut kind, mut body)) = entry(when) else {
            return found;
        };
        let batch = kind == "Batch";
        if batch && let Some((inner, event)) = entry(body) {
            (kind, body) = (inner, event);
        }
        // Of all players together: "one or more opponents".
        let mut together = false;
        if kind == "AllPlayers"
            && let Some((inner, event)) = entry(body)
        {
            (kind, body) = (inner, event);
            together = true;
        }
        let key = if body.get("by").is_some() {
            "by"
        } else {
            "who"
        };
        let who = body.get(key).unwrap_or(&Value::Null);
        let quiet = match kind {
            "LifeGained" => ("gain life", "gains life"),
            "LifeLost" => ("lose life", "loses life"),
            "Drew" => ("draw a card", "draws a card"),
            "Proliferated" => ("proliferate", "proliferates"),
            "CoinFlipWon" => ("win a coin flip", "wins a coin flip"),
            "BecomesMonarch" => ("become the monarch", "becomes the monarch"),
            "Ventured" => ("venture into the dungeon", "ventures into the dungeon"),
            "Surveilled" => ("surveil", "surveils"),
            "Did" => match body.get("action").and_then(Value::as_str) {
                Some("Scried") => ("scry", "scries"),
                Some("Surveilled") => ("surveil", "surveils"),
                Some("Investigated") => ("investigate", "investigates"),
                _ => ("", ""),
            },
            _ => ("", ""),
        };
        if !quiet.0.is_empty() {
            if Self::fields(body, &["who", "action"]).is_none()
                || (kind == "Did") != body.get("action").is_some()
            {
                return found;
            }
            if together {
                let players: &[&str] = match who.as_str() {
                    Some("Opponents") => {
                        &["one or more opponents", "one or more of your opponents"]
                    }
                    Some("EachPlayer") => &["one or more players"],
                    _ => &[],
                };
                for player in players {
                    found.extend(self.lit(place, &format!("{player} {}", quiet.0)));
                }
                return found;
            }
            for (player, third) in doers(who) {
                let verb = if third { quiet.1 } else { quiet.0 };
                found.extend(self.lit(place, &format!("{player} {verb}")));
            }
            return found;
        }
        match kind {
            "SpellCast" if !batch && Self::fields(body, &["what", "by"]).is_some() => {
                // Who casts it, by the event or by whose spell it is.
                let mut who = who.clone();
                let mut what = list(body, "what").to_vec();
                let held = json!({ "ControlledBy": "You" });
                if (who.is_null() || who == json!("You")) && what.contains(&held) {
                    what.retain(|item| *item != held);
                    who = json!("You");
                }
                let Some((what, end)) = super::clz_events::cast_from(&what, &who) else {
                    return found;
                };
                let mut what = super::clz_events::one_target(&what);
                what.push(json!("Spell"));
                for (player, third) in doers(&who) {
                    let verb = if third { "casts" } else { "cast" };
                    let hand = if third { "their hand" } else { "your hand" };
                    let Some(on) = self.lit(place, &format!("{player} {verb}")) else {
                        continue;
                    };
                    for on in self.a_group(&what, &on) {
                        found.extend(self.lit(&on, &end.swap_all("HAND", hand)));
                    }
                }
            }
            "Discarded" | "Milled" if Self::fields(body, &["what", "by"]).is_some() => {
                let bare = if kind == "Milled" { "mill" } else { "discard" };
                let seen = Seen {
                    who: list(body, "what").to_vec(),
                    many: batch,
                    cards: true,
                    source: false,
                };
                for (player, third) in doers(who) {
                    let end = if third { "s" } else { "" };
                    if let Some(on) = self.lit(place, &format!("{player} {bare}{end}")) {
                        found.extend(self.subject(&seen, &on).into_iter().map(|(on, _)| on));
                    }
                }
            }
            "TappedForMana" if Self::fields(body, &["what", "by"]).is_some() => {
                for (player, third) in doers(who) {
                    let end = if third { "s" } else { "" };
                    if let Some(on) = self.lit(place, &format!("{player} tap{end}")) {
                        for on in self.a_group(list(body, "what"), &on) {
                            found.extend(self.lit(&on, "for mana"));
                        }
                    }
                }
            }
            "GroupAttacks" => found.extend(self.attack_with(body, place)),
            "PlayerAttacked" if Self::fields(body, &["who"]).is_some() => {
                for (player, third) in doers(who) {
                    let words: &[&str] = if third { &["is"] } else { &["are", "'re"] };
                    for word in words {
                        found.extend(self.lit(place, &format!("{player} {word} attacked")));
                    }
                }
                found.extend(
                    self.lit(place, "you're attacked")
                        .filter(|_| *who == json!("You")),
                );
            }
            "DealsDamage"
                if batch
                    && list(body, "source").is_empty()
                    && Self::fields(body, &["source", "to", "combat"]).is_some() =>
            {
                let damage = match body.get("combat").map(Value::as_bool) {
                    None => "dealt damage",
                    Some(Some(true)) => "dealt combat damage",
                    Some(_) => "dealt noncombat damage",
                };
                let to = body.get("to").unwrap_or(&json!({})).clone();
                let players: &[&str] = match (together, to.as_str()) {
                    (false, Some("You")) => &["you're", "you are"],
                    (false, Some("Opponents")) => &["an opponent is"],
                    (false, Some("EachPlayer")) => &["a player is"],
                    (false, Some("AttachedPlayer")) => &["enchanted player is"],
                    (true, Some("Opponents")) => &[
                        "your opponents are",
                        "one or more opponents are",
                        "one or more of your opponents are",
                    ],
                    (true, Some("EachPlayer")) => &["one or more players are"],
                    _ => &[],
                };
                for player in players {
                    found.extend(self.lit(place, &format!("{player} {damage}")));
                }
            }
            "DealsDamage"
                if batch
                    && together
                    && Self::fields(body, &["source", "to", "combat"]).is_some() =>
            {
                let damage = match body.get("combat").map(Value::as_bool) {
                    None => "deal damage",
                    Some(Some(true)) => "deal combat damage",
                    Some(_) => "deal noncombat damage",
                };
                let to: &[&str] = match body["to"].as_str() {
                    Some("Opponents") => {
                        &["one or more opponents", "one or more of your opponents"]
                    }
                    Some("EachPlayer") => &["one or more players"],
                    _ => &[],
                };
                let seen = Seen {
                    who: list(body, "source").to_vec(),
                    many: true,
                    cards: false,
                    source: false,
                };
                for (on, _) in self.subject(&seen, place) {
                    for to in to {
                        found.extend(self.lit(&on, &format!("{damage} to {to}")));
                    }
                }
            }
            "CountersPut" if Self::fields(body, &["what", "counter", "each"]).is_some() => {
                let kind = match body.get("counter") {
                    None => String::new(),
                    Some(Value::String(kind)) => kind.to_lowercase(),
                    Some(kind) => match kind.get("Other").and_then(Value::as_str) {
                        Some(kind) => kind.to_lowercase(),
                        None => return found,
                    },
                };
                let each = body.get("each") == Some(&json!(true));
                let heads: Vec<String> = if batch {
                    vec![format!("one or more {kind} counters are put on")]
                } else {
                    vec![
                        format!("a {kind} counter is put on"),
                        format!("an {kind} counter is put on"),
                    ]
                };
                let what = list(body, "what");
                let alone = is_this(what) || is_host(what);
                for on in self.any(place, &heads) {
                    if each || alone || !batch {
                        found.extend(self.a_group(what, &on));
                    } else if let Some(on) = self.lit(&on, "one or more") {
                        found.extend(self.some(what, true, false, &on));
                    } else {
                        // "Counters are put on planeswalkers you control".
                        found.extend(self.some(what, true, false, &on));
                    }
                }
            }
            _ => {}
        }
        found.extend(self.more_done(when, place));
        found
    }

    /// "You attack", "you attack with two or more creatures", "a player attacks".
    fn attack_with(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["what", "at_least"]).is_none() {
            return found;
        }
        let (sel, held) = without(list(body, "what"), "ControlledBy");
        let least = body.get("at_least").and_then(Value::as_u64).unwrap_or(1);
        let number = match least {
            1 => "one or more",
            2 => "two or more",
            3 => "three or more",
            4 => "four or more",
            5 => "five or more",
            6 => "six or more",
            _ => return found,
        };
        for (player, third) in doers(&held.unwrap_or_default()) {
            let verb = if third { "attacks" } else { "attack" };
            let Some(on) = self.lit(place, &format!("{player} {verb}")) else {
                continue;
            };
            if least == 1 && sel == [json!({ "Type": "Creature" })] {
                found.push(on.clone());
            }
            if let Some(on) = self.lit(&on, &format!("with {number}")) {
                found.extend(self.some(&sel, true, false, &on));
            }
        }
        if least > 1
            && let Some(on) = self.lit(place, number)
        {
            for on in self.some(list(body, "what"), true, false, &on) {
                found.extend(self.lit(&on, "attack"));
            }
        }
        found
    }
}
