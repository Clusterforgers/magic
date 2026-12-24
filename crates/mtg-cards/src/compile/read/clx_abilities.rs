//! clx: whole abilities in the words of a clause: the event, the cost or the condition around the steps from the other
//! writers, and what an event names for the steps ("that creature", "that player").

use serde_json::{Value, json};

use super::clx_names::{someone, this};
use super::clx_steps::{entry, list};
use super::clx_text::{Place, Said};
use super::clx_toward::{Script, Stood};

/// The card types an event's object may be called by.
fn nouns_of(sel: &[Value]) -> Vec<String> {
    let mut nouns = Vec::new();
    for item in sel {
        if let Some(kind) = item.get("Type").or_else(|| item.get("Subtype")) {
            nouns.extend(kind.as_str().map(str::to_lowercase));
        }
        if item == "Token" {
            nouns.push("token".to_owned());
        }
    }
    // Of what only its kind is asked the print goes on as of a creature: "a Vampire ... that creature".
    if sel.iter().any(|item| item.get("Subtype").is_some())
        && !sel.iter().any(|item| item.get("Type").is_some())
    {
        nouns.push("creature".to_owned());
    }
    nouns
}

/// The nouns that fit whichever of two events happened, when both name the same things.
fn either_noun(one: Vec<Said>, other: &[Said]) -> Vec<Said> {
    let same = one.len() == other.len()
        && one
            .iter()
            .zip(other)
            .all(|(a, b)| a.now == b.now && a.many == b.many && a.player == b.player);
    if !same {
        return Vec::new();
    }
    let mut one = one;
    for (said, other) in one.iter_mut().zip(other) {
        said.nouns.retain(|noun| other.nouns.contains(noun));
    }
    one
}

impl Script<'_> {
    /// The places after the ability.
    pub(super) fn ability(&self, ability: &Value, place: &Place) -> Vec<Place> {
        let Some((kind, body)) = entry(ability) else {
            return Vec::new();
        };
        let mut found = match kind {
            "Spell" if Self::fields(body, &["targets", "effects"]).is_some() => {
                self.body(body, place)
            }
            "Triggered" => self.triggered(body, place),
            "Activated" | "Loyalty" => self.framed(kind, body, &[], place, None),
            "Replacement" => self.as_enters(body, place),
            _ => Vec::new(),
        };
        if matches!(kind, "Static" | "Rule" | "Replacement" | "CostModifier") {
            found.extend(self.whole_leaf(ability, place));
            if kind == "Static" {
                found.extend(self.sized(body, place));
                found.extend(self.static_changes(body, place));
            }
            found.extend(self.as_long_as(kind, body, place));
        }
        Self::few(&mut found);
        found
    }

    /// "~'s power and toughness are each equal to ...".
    fn sized(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(body, &["affected", "mods", "defining"]) else {
            return Vec::new();
        };
        let [one] = list(body, "mods") else {
            return Vec::new();
        };
        let (Some(of), Some(size)) = (fields.get("affected"), one.get("SetPT")) else {
            return Vec::new();
        };
        let same = size.get("power").is_some_and(Value::is_object)
            && size.get("power") == size.get("toughness")
            && (*of != json!("This") || fields.get("defining") == Some(&json!(true)));
        if !same {
            return Vec::new();
        }
        let mut found = Vec::new();
        for on in self.owner(of, place) {
            if let Some(on) = self.lit(&on, "power and toughness are each equal to") {
                found.extend(self.amount(&size["power"], &on));
            }
        }
        found
    }

    /// The targets and steps of an ability, every one said.
    pub(super) fn body(&self, body: &Value, place: &Place) -> Vec<Place> {
        let targets = list(body, "targets");
        let script = self.with_targets(targets);
        let mut found = Vec::new();
        let mut starts = vec![place.clone()];
        // "Choose target opponent. ...", "choose two target creatures, then ...".
        if let Some(on) = script.lit(place, "choose") {
            let mut named = vec![on];
            for at in 0..targets.len() as u64 {
                let mut next = Vec::new();
                for on in &named {
                    let on = if at == 0 {
                        Some(on.clone())
                    } else {
                        script.lit(on, "and")
                    };
                    let all = on.map_or_else(Vec::new, |on| script.target(at, &on));
                    next.extend(all.into_iter().map(|(on, _)| on));
                }
                starts.extend(
                    next.iter()
                        .filter_map(|on| script.lit(on, ".").or_else(|| script.lit(on, ". then"))),
                );
                named = next;
            }
        }
        let steps = starts
            .iter()
            .flat_map(|start| script.steps(list(body, "effects"), start));
        for on in steps.collect::<Vec<_>>() {
            let all =
                (0..targets.len()).all(|at| on.find(&json!({ "Target": at }), true).is_some());
            if all && on.owed.is_empty() {
                found.extend(script.settled(&on));
            }
        }
        found
    }

    /// The places after what the other writers put before the steps, with the words after them.
    pub(super) fn heads(&self, stood: &Stood, place: &Place) -> Vec<(Place, Vec<String>)> {
        let mut heads: Vec<(Place, Vec<String>)> = Vec::new();
        for (mut head, tail) in self.frames(stood) {
            if head.last().is_some_and(|word| word == "you") {
                head.pop();
            }
            let mut after = self.follow(&head, stood, place, false);
            if let Some(head) = super::clx_events::either_when(&head) {
                after.extend(self.follow(&head, stood, place, false));
            }
            for on in after {
                if !heads
                    .iter()
                    .any(|(known, end)| known.at == on.at && *end == tail)
                {
                    heads.push((on, tail.clone()));
                }
            }
        }
        heads
    }

    /// The words around the steps from the other writers, then the steps.
    fn framed(
        &self,
        kind: &str,
        body: &Value,
        named: &[Said],
        place: &Place,
        condition: Option<&Value>,
    ) -> Vec<Place> {
        let mut frame = body.clone();
        if let Some(fields) = frame.as_object_mut() {
            fields.remove("targets");
            fields.insert("effects".to_owned(), json!([{ "Proliferate": {} }]));
        }
        let stood = Self::stood_whole(&json!({ kind: frame }));
        let mut found = Vec::new();
        let mut heads = self.heads(&stood, place);
        if heads.is_empty() && kind == "Triggered" {
            for stood in Self::stood_events(&frame, place) {
                heads.extend(self.heads(&stood, place));
            }
        }
        if heads.is_empty()
            && kind == "Triggered"
            && Self::fields(&frame, &["when", "effects"]).is_some()
        {
            heads.extend(
                self.event_words(&frame, place)
                    .into_iter()
                    .map(|on| (on, Vec::new())),
            );
        }
        for (mut on, tail) in heads {
            on.said.clear();
            on = on.saying(this());
            for said in named {
                on = on.saying(said.clone());
            }
            let starts = match condition {
                None => vec![on],
                Some(condition) => {
                    let mut starts = Vec::new();
                    if let Some(on) = self.lit(&on, "if") {
                        for on in self.condition(condition, &on) {
                            starts.extend(self.lit(&on, ","));
                        }
                    }
                    starts
                }
            };
            for on in starts {
                for on in self.body(body, &on) {
                    found.extend(self.follow(&tail, &stood, &on, false));
                }
            }
        }
        found
    }

    /// A triggered ability, its own "if" worded here or with the event by the other writers.
    fn triggered(&self, body: &Value, place: &Place) -> Vec<Place> {
        let named = Self::event(&body["when"]);
        let mut found = Vec::new();
        if let Some(condition) = body.get("if") {
            let mut bare = body.clone();
            if let Some(fields) = bare.as_object_mut() {
                fields.remove("if");
            }
            found = self.framed("Triggered", &bare, &named, place, Some(condition));
        }
        if found.is_empty() {
            found = self.framed("Triggered", body, &named, place, None);
        }
        found
    }

    /// What the event of a trigger names for its steps, the last named last.
    #[allow(clippy::too_many_lines)]
    pub(super) fn event(when: &Value) -> Vec<Said> {
        let Some((kind, body)) = entry(when) else {
            return Vec::new();
        };
        if kind == "AnyOf" {
            let mut all = when["AnyOf"]
                .as_array()
                .into_iter()
                .flatten()
                .map(Self::event);
            let first = all.next().unwrap_or_default();
            return all.fold(first, |one, other| either_noun(one, &other));
        }
        if kind == "StepBegins" {
            let noun = match body.get("whose").and_then(Value::as_str) {
                None | Some("EachPlayer") => "player",
                Some("Opponents") => "opponent",
                _ => return Vec::new(),
            };
            let mut said = someone(&json!("Triggering"), noun, false);
            said.now.push(json!("TriggeringPlayer"));
            said.now.push(json!("ActivePlayer"));
            return vec![said];
        }
        if kind == "Batch"
            && let Some((inner, _)) = entry(body)
        {
            let mut found = Self::event(body);
            if inner != "DealsDamage" {
                for said in &mut found {
                    said.many = !said.player;
                }
            }
            return found;
        }
        let what = list(
            body,
            if body.get("what").is_some() {
                "what"
            } else {
                "source"
            },
        );
        let actor = matches!(
            kind,
            "Sacrificed"
                | "Discarded"
                | "LifeGained"
                | "LifeLost"
                | "Drew"
                | "Draw"
                | "Did"
                | "TappedForMana"
        );
        let mut found = Vec::new();
        if actor {
            let who = body.get("by").or_else(|| body.get("who"));
            let opponents = who == Some(&json!("Opponents"))
                || what
                    .iter()
                    .any(|item| item.get("ControlledBy") == Some(&json!("Opponents")));
            let you = who == Some(&json!("You"))
                || what
                    .iter()
                    .any(|item| item.get("ControlledBy") == Some(&json!("You")));
            if !you {
                let noun = if opponents { "opponent" } else { "player" };
                found.push(someone(&json!("TriggeringPlayer"), noun, false));
            }
        }
        if what.is_empty() {
            return found;
        }
        let is_this = what.iter().any(|item| item == "This");
        let attached = what.iter().find_map(|item| item.get("Is"));
        let mut nouns = nouns_of(what);
        let event = if kind == "DealsDamage" {
            "Dealer"
        } else {
            "Triggering"
        };
        let mut now = vec![json!(event)];
        if is_this {
            now.push(json!("This"));
        }
        if let Some(name) = attached {
            now.push(name.clone());
            nouns.push("creature".to_owned());
        }
        if kind == "SpellCast" {
            nouns = vec!["spell".to_owned()];
        } else if !matches!(kind, "Discarded" | "Cycled") {
            nouns.push("permanent".to_owned());
        }
        if matches!(kind, "Attacks" | "Blocks" | "BecomesBlocked") {
            nouns.push("creature".to_owned());
        }
        if kind == "Discarded"
            || (kind == "ZoneChange" && body.get("to") != Some(&json!("Battlefield")))
        {
            nouns.push("card".to_owned());
        }
        let object = Said {
            now,
            was: Vec::new(),
            nouns,
            many: matches!(kind, "GroupAttacks" | "Batch"),
            player: false,
        };
        let opponents = what.iter().any(|item| {
            item.get("ControlledBy") == Some(&json!("Opponents"))
                || item.get("OwnedBy") == Some(&json!("Opponents"))
        });
        let holder = |noun: &str| {
            let mut said = someone(&json!({ "ControllerOf": "Triggering" }), noun, false);
            said.now.push(json!("TriggeringPlayer"));
            said
        };
        if kind == "SpellCast" {
            let mine = what
                .iter()
                .any(|item| item.get("ControlledBy") == Some(&json!("You")));
            if !mine {
                found.push(holder(if opponents { "opponent" } else { "player" }));
            }
        } else if opponents && kind != "DealsDamage" && !actor {
            let mut said = holder("opponent");
            said.now.truncate(1);
            found.push(said);
        }
        found.push(object);
        // "Becomes blocked by a creature, ... that creature": the blocker is named last.
        let by = list(body, "by");
        if kind == "BecomesBlocked" && !by.is_empty() {
            let mut nouns = nouns_of(by);
            nouns.push("permanent".to_owned());
            found.push(Said {
                now: vec![json!("Dealer")],
                was: Vec::new(),
                nouns,
                many: false,
                player: false,
            });
        }
        if kind == "DealsDamage" {
            match body.get("to").and_then(Value::as_str) {
                Some("EachPlayer") => found.push(hurt("player")),
                Some("Opponents") => found.push(hurt("opponent")),
                Some(_) => {}
                None => {
                    if let Some(sel) = body.get("to").and_then(|to| to.get("Each")?.as_array()) {
                        let mut nouns = nouns_of(sel);
                        nouns.push("permanent".to_owned());
                        found.push(Said {
                            now: vec![json!("Triggering")],
                            was: Vec::new(),
                            nouns,
                            many: false,
                            player: false,
                        });
                    }
                }
            }
        }
        found
    }

    /// "As ~ enters, ...".
    fn as_enters(&self, body: &Value, place: &Place) -> Vec<Place> {
        let steps = &body["by"]["AsEnters"];
        let fits = Self::fields(body, &["when", "by"]).is_some()
            && body["when"] == json!({ "Enters": { "what": ["This"] } })
            && steps.is_array();
        if !fits {
            return Vec::new();
        }
        self.lit(place, "as ~ enters ,")
            .map_or_else(Vec::new, |on| {
                self.body(&json!({ "effects": steps }), &on.saying(this()))
            })
    }

    /// The condition of a rule, before or after the rest of it as the other writers word that.
    fn as_long_as(&self, kind: &str, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(condition) = body.get("condition") else {
            return found;
        };
        let mut rest = body.clone();
        if let Some(fields) = rest.as_object_mut() {
            fields.remove("condition");
        }
        let changes = |place: &Place| -> Vec<Place> {
            let mut found = self.whole_leaf(&json!({ kind: rest }), place);
            if kind == "Static" {
                found.extend(self.static_changes(&rest, place));
            }
            found
        };
        let here = place.clone().saying(this());
        if let Some(on) = self.lit(&here, "as long as") {
            for on in self.condition(condition, &on) {
                if let Some(on) = self.lit(&on, ",") {
                    found.extend(changes(&on));
                }
            }
        }
        for mut on in changes(place) {
            if on.said.is_empty() {
                on = on.saying(this());
            }
            if let Some(on) = self.lit(&on, "as long as") {
                found.extend(self.condition(condition, &on));
            }
        }
        found
    }
}

/// The player dealt damage.
fn hurt(noun: &str) -> Said {
    let mut said = someone(&json!("Triggering"), noun, false);
    said.now.push(json!("TriggeringPlayer"));
    said
}
