//! clx: whole abilities in the words of a clause: the event, the cost or the condition around the steps from the other
//! writers, and what an event names for the steps ("that creature", "that player").

use serde_json::{Value, json};

use super::clx_names::{someone, this};
use super::clx_steps::{entry, list};
use super::clx_text::{Place, Said};
use super::clx_toward::{Script, Stood};

/// The card types an event's object may be called by.
pub(super) fn nouns_of(sel: &[Value]) -> Vec<String> {
    let mut nouns = Vec::new();
    for item in sel {
        if let Some(kind) = item.get("Type").or_else(|| item.get("Subtype")) {
            nouns.extend(kind.as_str().map(str::to_lowercase));
        }
        if item == "Token" {
            nouns.push("token".to_owned());
        }
        // "~ or another Dinosaur you control": whichever it was, the print goes on as of the other.
        if let [first, other] = list(item, "AnyOf")
            && first == "This"
        {
            nouns.extend(nouns_of(&super::clz_together::parts(other)));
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

/// What the statement before its condition is about: the thing the source is attached to, else the source.
fn said_first(rest: &Value) -> Said {
    let mut said = this();
    if rest["affected"] == "Attached" {
        said.now = vec![json!("Attached")];
        said.nouns = vec!["creature".to_owned(), "permanent".to_owned()];
    }
    said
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
            "Replacement" => {
                let mut found = self.as_enters(body, place);
                found.extend(self.chooses_a_word(body, place));
                found.extend(self.asks_a_number(body, place));
                found.extend(self.devours(body, place));
                found
            }
            "AltCast" => self.cast_otherwise(body, place),
            "CastOnly" => self.casts_only(body, place),
            "OpeningReveal" => self.shown_at_the_start(body, place),
            _ => Vec::new(),
        };
        if !matches!(kind, "Static" | "Rule" | "Replacement" | "CostModifier") {
            found.extend(self.worded("ability", ability, place));
        }
        if kind == "Activated" {
            found.extend(self.exhausts(body, place));
            if found.is_empty() {
                found.extend(self.activated(body, place));
                found.extend(self.x_is_not_zero(body, place));
            }
        }
        if matches!(kind, "Static" | "Rule" | "Replacement" | "CostModifier") {
            found.extend(self.whole_leaf(ability, place));
            found.extend(self.stated(kind, body, place));
            if kind == "Static" {
                found.extend(self.sized(body, place));
                found.extend(self.one_side(body, place));
                found.extend(self.static_changes(body, place));
                found.extend(self.becomes(body, place));
                if found.is_empty() {
                    found.extend(self.static_named(body, place));
                }
                if found.is_empty() {
                    found.extend(self.while_each_is(body, place));
                }
            }
            if kind == "Replacement" {
                found.extend(self.enters_as_a_copy(body, place));
                found.extend(self.damage_changed(body, place));
                found.extend(self.exiles_each(body, place));
            }
            if kind == "Rule" {
                found.extend(self.permits(body, false, place));
                found.extend(self.rule_while(body, place));
                found.extend(self.mana_made(body, place));
            }
            if kind == "CostModifier" {
                found.extend(self.costs_less(body, place));
                found.extend(self.equips_for_less(body, place));
                if found.is_empty() {
                    found.extend(self.more_costs(body, place));
                }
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
            && (*of != json!("This")
                || fields.get("defining") == Some(&json!(true))
                || self.in_quotes(place));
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
        let paired = super::czb_each::paired(body);
        let body = paired.as_ref().unwrap_or(body);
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
                    next.extend(all.into_iter().map(|(mut on, _)| {
                        if let Some(said) = on.said.last_mut() {
                            super::cza_steps::called_chosen(said);
                        }
                        on
                    }));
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
            let aimed = on.aims();
            let all = (0..targets.len()).all(|at| aimed.contains(&json!({ "Target": at })));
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
            // "{T}, Unattach Shuriken": the Equipment that gives the ability, not the creature that has it.
            if let Some(at) = head.windows(2).position(|pair| pair == ["unattach", "~"]) {
                let mut head = head.clone();
                "~~".clone_into(&mut head[at + 1]);
                after.extend(self.follow(&head, stood, place, false));
            }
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
    #[expect(clippy::too_many_lines, reason = "one case after the other")]
    pub(super) fn framed(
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
        let limit = super::clz_piles::limit_words(kind, body);
        if let (Some(_), Some(fields)) = (limit, frame.as_object_mut()) {
            fields.remove("limit");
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
        let mut heads: Vec<(Place, Vec<String>, bool)> = heads
            .into_iter()
            .map(|(on, tail)| (on, tail, false))
            .collect();
        if kind == "Triggered" && (heads.is_empty() || condition.is_some()) {
            heads.extend(self.event_heads(&frame, condition, place));
        }
        for (mut on, tail, told) in heads {
            on.said.clear();
            on = on.saying(this());
            let alone = |said: &Said| said.player || said.is(&json!("This"), false);
            if named.iter().all(alone) && (told || body.get("if").is_some()) {
                on = self.host_said(place.at, on);
            }
            if let Some(zone) = super::cza_names::event_zone(&body["when"]) {
                on.zones.push((json!("Triggering"), zone.to_owned()));
            }
            if ["DealsDamage", "IsDealtDamage"].iter().any(|kind| {
                let when = &body["when"];
                when.get(kind).is_some() || when["Batch"].get(kind).is_some()
            }) {
                on.lets
                    .push((super::clx_amounts::HURT.to_owned(), json!("Triggering")));
            }
            if body["when"]["Discarded"]["by"] == "You"
                || body["when"]["Batch"]["Discarded"]["by"] == "You"
            {
                on.lets
                    .push((super::czb_small::THREW.to_owned(), json!(true)));
            }
            if let Some(source) = super::czb_linked::a_source(&body["when"]) {
                on = on.saying(source);
            }
            for words in super::clz_amounts::event_amount(&body["when"]).unwrap_or_default() {
                on.lets
                    .push((super::clz_amounts::ABOUT.to_owned(), json!(words)));
            }
            for said in named {
                on = on.saying(said.clone());
            }
            // Whose card it is that moved: "a card is put into your graveyard ... return it to your hand".
            let when = &body["when"];
            let moved = [
                &when["ZoneChange"],
                &when["ZoneChangeExcept"],
                &when["Batch"]["ZoneChange"],
            ]
            .into_iter()
            .find_map(|when| super::clx_groups::owner_in(list(when, "what")));
            if let Some(owner) = moved {
                on = on.owned(&json!("Triggering"), Some(owner));
            }
            on = super::cza_names::discarded(on, body);
            // A card that triggers in its owner's graveyard is yours; one that died may be another player's (CR 603.3a).
            let when = &body["when"]["ZoneChange"];
            let died = when["what"] == json!(["This"]) && when["to"] == "Graveyard";
            let lies = body.get("from") == Some(&json!("Graveyard"));
            if lies {
                on = on.owned(&json!("This"), Some(&json!("You")));
            }
            if lies || died {
                on.zones.push((json!("This"), "Graveyard".to_owned()));
            }
            let starts = match condition.filter(|_| !told) {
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
                let on = self.chooses_their_opponent(body, &on).unwrap_or(on);
                for on in self.body(body, &on) {
                    for on in self.follow(&tail, &stood, &on, false) {
                        found.extend(limit.map_or(Some(on.clone()), |words| self.lit(&on, words)));
                    }
                }
            }
        }
        found
    }

    /// A triggered ability, its own "if" worded here or with the event by the other writers.
    fn triggered(&self, body: &Value, place: &Place) -> Vec<Place> {
        let named = super::cza_events::named(&body["when"], Self::event(&body["when"]));
        let mut found = Vec::new();
        // The condition is asked again as the ability resolves, so its first step need not.
        let asked = match list(body, "effects") {
            [one] if body.get("if").is_some() => one
                .get("If")
                .filter(|one| one.get("condition") == body.get("if"))
                .filter(|one| one.get("otherwise").is_none())
                .map(|one| one["then"].clone()),
            _ => None,
        };
        let plain = asked.map(|steps| {
            let mut plain = body.clone();
            plain["effects"] = steps;
            plain
        });
        let body = plain.as_ref().unwrap_or(body);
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
        if kind == "StepBegins" && body.get("whose") == Some(&json!({ "ControllerOf": "Attached" }))
        {
            let host = Said {
                now: vec![json!("Attached")],
                was: Vec::new(),
                nouns: ["creature", "permanent", "land", "artifact"]
                    .map(str::to_owned)
                    .to_vec(),
                many: false,
                player: false,
            };
            let mut player = someone(&json!("Triggering"), "player", false);
            player.now.extend([
                json!("TriggeringPlayer"),
                json!("ActivePlayer"),
                json!({ "ControllerOf": "Attached" }),
            ]);
            return vec![host, player];
        }
        if kind == "StepBegins" {
            let noun = match body.get("whose").and_then(Value::as_str) {
                Some("Opponents") => "opponent",
                None | Some("EachPlayer" | "AttachedPlayer" | "Chosen") => "player",
                _ => return Vec::new(),
            };
            let mut said = someone(&json!("Triggering"), noun, false);
            said.now.extend(
                body.get("whose")
                    .filter(|whose| *whose == "AttachedPlayer" || *whose == "Chosen")
                    .cloned(),
            );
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
        if what.is_empty() && kind != "SpellCast" {
            // "A permanent is returned to a player's hand": the player is the owner.
            if kind == "ZoneChange" && body.get("to") == Some(&json!("Hand")) {
                found.push(someone(
                    &json!({ "OwnerOf": "Triggering" }),
                    "player",
                    false,
                ));
            }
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
            many: matches!(kind, "GroupAttacks" | "GroupAttacksAt" | "Batch"),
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
            let mine = body.get("by") == Some(&json!("You"))
                || what
                    .iter()
                    .any(|item| item.get("ControlledBy") == Some(&json!("You")));
            let opponents = opponents || body.get("by") == Some(&json!("Opponents"));
            if !mine {
                found.push(holder(if opponents { "opponent" } else { "player" }));
            }
        } else if opponents && kind != "DealsDamage" && !actor {
            let mut said = holder("opponent");
            said.now.truncate(1);
            // "Put into an opponent's graveyard" names whose card it is.
            if what.contains(&json!({ "OwnedBy": "Opponents" })) {
                said.now.push(json!({ "OwnerOf": "Triggering" }));
            }
            found.push(said);
        } else if kind == "ZoneChange"
            && body.get("to") == Some(&json!("Hand"))
            && super::clx_groups::owner_in(what).is_none()
            && !what
                .iter()
                .any(|item| item.get("ControlledBy").is_some() || item == "This")
        {
            // "Returned to a player's hand": the player is the owner.
            found.push(someone(
                &json!({ "OwnerOf": "Triggering" }),
                "player",
                false,
            ));
        } else if kind == "GroupAttacksAt"
            && let Some(noun) = match body.get("at").and_then(Value::as_str) {
                Some("EachPlayer") => Some("player"),
                Some("Opponents") => Some("opponent"),
                _ => None,
            }
        {
            found.push(someone(&json!("Against"), noun, false));
        }
        found.push(object);
        found.extend(Self::cle3_lone_target(kind, what));
        // "Becomes blocked by a creature, ... that creature": the blocker is named last.
        let by = list(body, "by");
        if kind == "BecomesBlocked" && !by.is_empty() {
            let mut nouns = nouns_of(by);
            nouns.push("permanent".to_owned());
            let mut now = vec![json!("Dealer")];
            let this = by.iter().any(|item| item == "This");
            if this {
                now.push(json!("This"));
            }
            let host = by.iter().find_map(|item| item.get("Is"));
            now.extend(host.cloned());
            if host.is_some() {
                nouns.push("creature".to_owned());
            }
            let blocker = Said {
                now,
                was: Vec::new(),
                nouns,
                many: false,
                player: false,
            };
            // "~ blocks a creature": the blocker is named first.
            let at = found.len() - usize::from(this || host.is_some());
            found.insert(at, blocker);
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
    pub(super) fn as_long_as(&self, kind: &str, body: &Value, place: &Place) -> Vec<Place> {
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
            found.extend(self.stated(kind, &rest, place));
            match kind {
                "Static" => {
                    found.extend(self.static_changes(&rest, place));
                    found.extend(self.becomes(&rest, place));
                    if found.is_empty() {
                        found.extend(self.static_named(&rest, place));
                    }
                }
                "Replacement" => {
                    found.extend(self.damage_changed(&rest, place));
                    found.extend(self.exiles_each(&rest, place));
                }
                "Rule" => found.extend(self.permits(&rest, false, place)),
                "CostModifier" => {
                    found.extend(self.costs_less(&rest, place));
                    if found.is_empty() {
                        found.extend(self.more_costs(&rest, place));
                    }
                }
                _ => {}
            }
            found
        };
        // "Enchanted land is a 4/4 creature": what the host must be is in its name.
        let host = &condition["Matches"];
        if kind == "Static"
            && Self::fields(condition, &["Matches"]).is_some()
            && host["subject"] == "Attached"
            && let [one] = list(host, "selector")
            && let Some(noun) = one.get("Type").and_then(Value::as_str)
            && self
                .lit(place, &format!("enchanted {}", noun.to_lowercase()))
                .is_some()
        {
            found.extend(changes(place));
        }
        let here = place.clone().saying(this());
        found.extend(self.first_each_turn(kind, body, place));
        for (at, words) in super::cly_whiles::spans(condition) {
            if at {
                if let Some(on) = self.lit(&here, words) {
                    found.extend(changes(&on));
                }
            } else {
                found.extend(changes(place).iter().filter_map(|on| self.lit(on, words)));
            }
        }
        for on in self.in_your_turn(condition, &here) {
            found.extend(changes(&on));
        }
        if let Some(on) = self.lit(&here, "if") {
            for on in self.condition(condition, &on) {
                if let Some(on) = self.lit(&on, ",") {
                    found.extend(changes(&on));
                }
            }
        }
        if let Some(on) = self.lit(&here, "as long as") {
            for on in self.condition(condition, &on) {
                if let Some(on) = self.lit(&on, ",") {
                    found.extend(changes(&on));
                }
            }
        }
        for mut on in changes(place) {
            if on.said.is_empty() {
                on = on.saying(said_first(&rest));
            }
            for words in ["as long as", "if"] {
                if let Some(on) = self.lit(&on, words) {
                    found.extend(self.condition(condition, &on));
                }
            }
            if let Some(on) = self.lit(&on, "unless") {
                let other = super::cly_whiles::opposite(condition);
                found.extend(self.condition(&other, &on));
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
