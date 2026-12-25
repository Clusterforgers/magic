//! cly: damage that is prevented or changed ("prevent all combat damage that would be dealt to you this turn", "if a source
//! would deal damage to ~, it deals double that damage to ~ instead") and the draw a shield replaces.

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The damage a shield or a replacement waits for.
pub(super) struct Hurt {
    /// To whom, when it says so.
    pub(super) to: Option<Value>,
    /// The qualities of what deals it.
    pub(super) source: Vec<Value>,
    /// "Combat ", "noncombat " or nothing.
    kind: &'static str,
    /// How long it holds: "this turn", "this combat" or nothing.
    pub(super) span: &'static str,
}

impl Hurt {
    /// The damage of the event, when nothing else is asked of it.
    pub(super) fn of(body: &Value) -> Option<Hurt> {
        let damage = body.get("when")?.get("Damage")?;
        Script::fields(&body["when"], &["Damage"])?;
        Script::fields(damage, &["to", "source", "combat"])?;
        let span = match body.get("duration").map(|span| span.as_str()) {
            None => "",
            Some(Some("UntilEndOfTurn")) => "this turn",
            Some(Some("UntilEndOfCombat")) => "this combat",
            Some(_) => return None,
        };
        let mut source = list(damage, "source").to_vec();
        // A creature or an artifact that deals damage is a permanent, and a source is there too.
        source.retain(|item| {
            *item != json!({ "In": "Battlefield" })
                && *item != json!({ "AnyOf": [{ "In": "Battlefield" }, { "In": "Stack" }] })
        });
        Some(Hurt {
            to: damage.get("to").cloned(),
            source,
            kind: match damage.get("combat").map(serde_json::Value::as_bool) {
                None => "",
                Some(Some(true)) => "combat ",
                Some(Some(false)) => "noncombat ",
                Some(None) => return None,
            },
            span,
        })
    }
}

/// Whether the choice is of any source there is.
pub(super) fn any_source(from: &Value) -> bool {
    let sources = json!({ "Each": [{ "AnyOf": [
        { "In": "Battlefield" }, { "In": "Stack" }, { "In": "Command" }
    ] }] });
    *from == sources
}

/// The words of a union of colours, types and subtypes: "red or artifact", "instant or sorcery".
fn kinds(item: &Value) -> Option<(String, bool)> {
    let word = |item: &Value| -> Option<(String, bool)> {
        let one = item.as_object().filter(|fields| fields.len() == 1)?;
        let (key, word) = one.iter().next()?;
        let word = word.as_str()?.to_lowercase();
        let spell = key == "Type" && (word == "instant" || word == "sorcery");
        ["Color", "Type", "Subtype"]
            .contains(&key.as_str())
            .then_some((word, spell))
    };
    let Some(all) = item.get("AnyOf").and_then(Value::as_array) else {
        return word(item);
    };
    let words: Vec<(String, bool)> = all.iter().map(word).collect::<Option<_>>()?;
    let [(a, x), (b, y)] = words.as_slice() else {
        return None;
    };
    Some((format!("{a} or {b}"), *x && *y))
}

impl Script<'_> {
    /// A source as the one that "would deal damage": "a source", "a red source you control", "target creature".
    pub(super) fn dealer(&self, source: &[Value], place: &Place) -> Vec<Place> {
        if source.is_empty() {
            return ["a source", "any source"]
                .iter()
                .filter_map(|words| self.lit(place, words))
                .collect();
        }
        if let [one] = source {
            if one == "Spell" {
                return self.lit(place, "a spell").into_iter().collect();
            }
            let name = if one == "This" {
                Some(one)
            } else {
                one.get("Is")
            };
            if let Some(name) = name {
                return Self::places(self.object(name, place));
            }
        }
        let mut found: Vec<Place> = self
            .one_of(source, false, place)
            .into_iter()
            .map(|(on, _)| on)
            .collect();
        // "A red instant or sorcery spell you control", "another source you control".
        let mut words = Vec::new();
        let (mut spells, mut whose, mut article) = (false, String::new(), "a");
        for item in source {
            if *item == json!({ "ControlledBy": "You" }) {
                " you control".clone_into(&mut whose);
            } else if *item == json!({ "ControlledBy": "Opponents" }) {
                " an opponent controls".clone_into(&mut whose);
            } else if item == "Other" {
                article = "another";
            } else if let Some((word, spell)) = kinds(item) {
                spells |= spell;
                // Colours come before kinds.
                let at = if item.get("Color").is_some() {
                    0
                } else {
                    words.len()
                };
                words.insert(at, word);
            } else {
                return found;
            }
        }
        let words = words.join(" ");
        for article in [article, "an"] {
            for noun in ["source", "spell"].iter().take(if spells { 2 } else { 1 }) {
                found.extend(self.lit(place, &format!("{article} {words} {noun}{whose}")));
            }
        }
        found
    }

    /// Those that deal damage after "by": "~", "artifact creatures", "creatures other than target creature".
    fn dealt_by(&self, source: &[Value], place: &Place) -> Vec<Place> {
        let Some(on) = self.lit(place, "by") else {
            return Vec::new();
        };
        if let [one] = source {
            let name = if one == "This" {
                Some(one)
            } else {
                one.get("Is")
            };
            if let Some(name) = name {
                return Self::places(self.object(name, &on));
            }
            if *one == json!({ "ControlledBy": "Opponents" }) {
                return self
                    .lit(&on, "sources your opponents control")
                    .into_iter()
                    .collect();
            }
            if *one == json!({ "Not": { "ControlledBy": "You" } }) {
                return self
                    .lit(&on, "sources you don't control")
                    .into_iter()
                    .collect();
            }
            if let Some(kind) = one["Not"].get("Subtype").and_then(Value::as_str) {
                let words = format!("non-{} sources", kind.to_lowercase());
                return self.lit(&on, &words).into_iter().collect();
            }
            if *one == json!({ "AnyOf": [{ "Type": "Instant" }, { "Type": "Sorcery" }] }) {
                return self
                    .lit(&on, "instant and sorcery spells")
                    .into_iter()
                    .collect();
            }
        }
        let mut found: Vec<Place> = self
            .group(source, true, &on)
            .into_iter()
            .map(|(on, _)| on)
            .collect();
        // "Creatures other than target creature".
        for (at, item) in source.iter().enumerate() {
            let Some(name) = item["Not"].get("Is") else {
                continue;
            };
            let mut rest = source.to_vec();
            rest.remove(at);
            for (on, _) in self.group(&rest, true, &on) {
                if let Some(on) = self.lit(&on, "other than") {
                    found.extend(Self::places(self.object(name, &on)));
                }
            }
        }
        found
    }

    /// Whom it would be dealt to.
    pub(super) fn dealt_to(&self, to: &Value, place: &Place) -> Vec<Place> {
        let fixed: &[&str] = match to.as_str() {
            Some("You") => &["you"],
            Some("Opponents") => &["an opponent"],
            Some("EachPlayer") => &["a player"],
            Some("AttachedPlayer") => &["enchanted player"],
            _ => &[],
        };
        if !fixed.is_empty() {
            return fixed
                .iter()
                .filter_map(|words| self.lit(place, words))
                .collect();
        }
        if let Some(sel) = to.get("Each").and_then(Value::as_array) {
            return self
                .group(sel, true, place)
                .into_iter()
                .map(|(on, _)| on)
                .collect();
        }
        if let Some([one, two]) = to.get("Union").and_then(Value::as_array).map(Vec::as_slice)
            && *one == you()
            && let Some(sel) = two.get("Each").and_then(Value::as_array)
        {
            let mut found = Vec::new();
            for joint in ["you and", "you and/or", "you and/or one or more"] {
                if let Some(on) = self.lit(place, joint) {
                    found.extend(self.group(sel, true, &on).into_iter().map(|(on, _)| on));
                }
            }
            return found;
        }
        Self::places(self.object(to, place))
    }

    /// "That would be dealt to you this turn by creatures": each part said, how long it holds where the text puts it.
    fn would_be_dealt(&self, hurt: &Hurt, place: &Place) -> Vec<Place> {
        let mut starts: Vec<(Place, bool)> = self
            .lit(place, "that would be dealt")
            .into_iter()
            .map(|on| (on, hurt.span.is_empty()))
            .collect();
        let spanned = |starts: &mut Vec<(Place, bool)>| {
            let more: Vec<(Place, bool)> = starts
                .iter()
                .filter(|(_, said)| !said)
                .filter_map(|(on, _)| Some((self.lit(on, hurt.span)?, true)))
                .collect();
            starts.extend(more);
        };
        spanned(&mut starts);
        if let Some(to) = &hurt.to {
            starts = starts
                .iter()
                .filter_map(|(on, said)| Some((self.lit(on, "to")?, *said)))
                .flat_map(|(on, said)| {
                    let ends = self.dealt_to(to, &on);
                    ends.into_iter().map(move |on| (on, said))
                })
                .collect();
            spanned(&mut starts);
        }
        if !hurt.source.is_empty() {
            starts = starts
                .iter()
                .flat_map(|(on, said)| {
                    let ends = self.dealt_by(&hurt.source, on);
                    ends.into_iter().map(move |on| (on, *said))
                })
                .collect();
            spanned(&mut starts);
        }
        starts
            .into_iter()
            .filter_map(|(on, said)| said.then_some(on))
            .collect()
    }

    /// "Would deal combat damage to you this turn": after the source, with whether whom it is dealt to was said.
    pub(super) fn would_deal(&self, hurt: &Hurt, place: &Place) -> Vec<Place> {
        let Some(on) = self.lit(place, &format!("would deal {}damage", hurt.kind)) else {
            return Vec::new();
        };
        let mut found = if let Some(to) = &hurt.to {
            self.lit(&on, "to")
                .map_or_else(Vec::new, |on| self.dealt_to(to, &on))
        } else {
            let mut ends = vec![on.clone()];
            ends.extend(self.lit(&on, "to a permanent or player"));
            ends
        };
        if !hurt.span.is_empty() {
            found = found
                .iter()
                .filter_map(|on| self.lit(on, hurt.span))
                .collect();
        }
        found
    }

    /// A shield of a step: all damage, the next so much, or the next time.
    pub(super) fn prevented(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["when", "by", "duration"]).is_none() {
            return found;
        }
        let by = &body["by"];
        if body["when"] == json!({ "Draw": {} })
            && body["duration"] == "UntilEndOfTurn"
            && let Some(steps) = by.get("InsteadNext").and_then(Value::as_array)
            && let Some(on) = self.lit(place, "the next time you would draw a card this turn ,")
        {
            if let Some(on) = self.lit(&on, "instead") {
                found.extend(self.inside(steps, &on));
            }
            for on in self.inside(steps, &on) {
                found.extend(self.lit(&on, "instead"));
            }
        }
        let Some(hurt) = Hurt::of(body).filter(|hurt| !hurt.span.is_empty()) else {
            return found;
        };
        if by == "PreventNext" {
            if let Some(on) = self.lit(place, "the next time") {
                for on in self.dealer(&hurt.source, &on) {
                    for on in self.would_deal(&hurt, &on) {
                        found.extend(self.lit(&on, ", prevent that damage"));
                    }
                }
            }
            return found;
        }
        let head = if by == "Prevent" {
            format!("prevent all {}damage", hurt.kind)
        } else if let Some(most) = by.get("PreventUpTo").and_then(Value::as_u64) {
            format!("prevent the next {most} {}damage", hurt.kind)
        } else {
            return found;
        };
        if let Some(on) = self.lit(place, &head) {
            found.extend(self.would_be_dealt(&hurt, &on));
        }
        found
    }

    /// The next time a source chosen as the ability resolves would deal damage: the choice and the shield in one sentence.
    pub(super) fn chosen_source(&self, effects: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let [first, second, ..] = effects else {
            return found;
        };
        let (Some(choice), Some(body)) = (first.get("Choose"), second.get("Shield")) else {
            return found;
        };
        let name = json!([{ "Is": { "Bound": choice.get("as") } }]);
        let fits = Self::fields(choice, &["from", "as"]).is_some()
            && Self::fields(body, &["when", "by", "duration"]).is_some();
        let Some(hurt) = Hurt::of(body)
            .filter(|hurt| fits && json!(hurt.source) == name && hurt.span == "this turn")
        else {
            return found;
        };
        let any = any_source(&choice["from"]);
        let sel = list(&choice["from"], "Each");
        let of_choice = |place: &Place| -> Vec<Place> {
            if any {
                return self
                    .lit(place, "a source of your choice")
                    .into_iter()
                    .collect();
            }
            // "A creature of your choice with shadow": the noun, whose choice it is, then the rest.
            let (kind, rest): (Vec<Value>, Vec<Value>) = sel
                .iter()
                .cloned()
                .partition(|item| item.get("Type").is_some());
            let mut ends = Vec::new();
            for (on, _) in self.one_of(&kind, false, place) {
                if let Some(on) = self.lit(&on, "of your choice") {
                    ends.extend(match rest.as_slice() {
                        [] => vec![on],
                        [one] => self.clause(one, false, &on),
                        _ => Vec::new(),
                    });
                }
            }
            ends
        };
        if body["by"] == "PreventNext" {
            if let Some(on) = self.lit(place, "the next time") {
                for on in of_choice(&on) {
                    for on in self.would_deal(&hurt, &on) {
                        found.extend(self.lit(&on, ", prevent that damage"));
                    }
                }
            }
        } else if let Some(most) = body["by"].get("PreventUpTo").and_then(Value::as_u64) {
            let plain = Hurt {
                source: Vec::new(),
                ..hurt
            };
            let head = format!("prevent the next {most} {}damage", plain.kind);
            if let Some(on) = self.lit(place, &head) {
                for on in self.would_be_dealt(&plain, &on) {
                    if let Some(on) = self.lit(&on, "by") {
                        found.extend(of_choice(&on));
                    }
                }
            }
        }
        found
    }

    /// An ability that changes damage for as long as it is there.
    pub(super) fn damage_changed(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(hurt) = Hurt::of(body).filter(|_| Self::fields(body, &["when", "by"]).is_some())
        else {
            return found;
        };
        let by = &body["by"];
        if by == "Prevent"
            && let Some(on) = self.lit(place, &format!("prevent all {}damage", hurt.kind))
        {
            for on in self.would_be_dealt(&hurt, &on) {
                found.push(on);
            }
        }
        let Some(on) = self.lit(place, "if") else {
            return found;
        };
        for on in self.dealer(&hurt.source, &on) {
            for on in self.would_deal(&hurt, &on) {
                if let Some(less) = by.get("PreventUpTo").and_then(Value::as_u64) {
                    found.extend(self.lit(&on, &format!(", prevent {less} of that damage")));
                    continue;
                }
                let so_much: Vec<String> = match (by["Multiply"].as_u64(), by["Add"].as_u64()) {
                    (Some(2), _) => {
                        vec!["double that damage".into(), "twice that much damage".into()]
                    }
                    (Some(3), _) => {
                        vec![
                            "triple that damage".into(),
                            "three times that much damage".into(),
                        ]
                    }
                    (_, Some(more)) => vec![format!("that much damage plus {more}")],
                    _ => return found,
                };
                for words in so_much {
                    let Some(on) = self.lit(&on, &format!(", it deals {words}")) else {
                        continue;
                    };
                    let mut ends = vec![on.clone()];
                    if let Some(on) = self.lit(&on, "to") {
                        match &hurt.to {
                            None => ends.extend(self.lit(&on, "that permanent or player")),
                            Some(to) if to == "AttachedPlayer" || to == "EachPlayer" => {
                                ends.extend(self.lit(&on, "that player"));
                            }
                            Some(to) => ends.extend(self.dealt_to(to, &on)),
                        }
                    }
                    found.extend(ends.iter().filter_map(|on| self.lit(on, "instead")));
                }
            }
        }
        found
    }

    /// "Flip a coin. If you win the flip, ... If you lose the flip, ...".
    pub(super) fn flipped(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["win", "lose", "heads"]).is_none() {
            return found;
        }
        let heads = body.get("heads") == Some(&json!(true));
        let words: [&[&str]; 2] = if heads {
            [
                &["if it comes up heads ,", "if the coin comes up heads ,"],
                &["if it comes up tails ,", "if the coin comes up tails ,"],
            ]
        } else {
            [&["if you win the flip ,"], &["if you lose the flip ,"]]
        };
        let mut starts = Vec::new();
        for on in self.doing(&you(), "flip", place) {
            starts.extend(self.lit(&on, "a coin"));
        }
        let sides = [list(body, "win"), list(body, "lose")];
        // Which result is told first is free: only one of them happens.
        for order in [[0, 1], [1, 0]] {
            if sides[order[0]].is_empty() {
                continue;
            }
            let mut on_side = starts.clone();
            for at in order {
                if sides[at].is_empty() {
                    continue;
                }
                let mut next = Vec::new();
                for on in &on_side {
                    let Some(on) = self.lit(on, ".") else {
                        continue;
                    };
                    for mut on in words[at].iter().filter_map(|words| self.lit(&on, words)) {
                        on.doer = None;
                        on = on.other_case(&place.said);
                        for on in self.inside(sides[at], &on) {
                            next.extend(self.settled(&on));
                        }
                    }
                }
                on_side = next;
            }
            found.extend(on_side);
        }
        found
    }

    /// What a spell or a kind of spells costs less or more: "~ costs {1} less to cast for each creature you control".
    pub(super) fn costs_less(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["applies_to", "change", "mana", "per"]).is_none() {
            return found;
        }
        let change = match body["change"].as_str() {
            Some("Reduce") => "less",
            Some("Increase") => "more",
            _ => return found,
        };
        let Some(mana) = body["mana"].as_str() else {
            return found;
        };
        let sel = list(body, "applies_to");
        let mut starts = Vec::new();
        if *sel == [json!("This")] {
            starts.extend(self.lit(place, "~ costs"));
        } else if sel.contains(&json!({ "ControlledBy": "You" })) {
            let mut spells: Vec<Value> = sel.to_vec();
            spells.retain(|item| *item != json!({ "ControlledBy": "You" }) && item != "Spell");
            spells.push(json!("Spell"));
            for (on, _) in self.group(&spells, true, place) {
                starts.extend(self.lit(&on, "you cast cost"));
            }
            if spells.len() == 1 {
                starts.extend(self.lit(place, "spells you cast cost"));
            }
            // "Aura and Equipment spells you cast": each kind of them.
            if let [one, _] = spells.as_slice()
                && one.get("AnyOf").is_some()
                && let Some((words, _)) = kinds(one)
            {
                let words = words.replace(" or ", " and ");
                starts.extend(self.lit(place, &format!("{words} spells you cast cost")));
            }
        } else if let [this, one] = sel
            && this == "This"
            && let Some(targets) = one.get("Targeting").and_then(Value::as_array)
            && body.get("per").is_none()
            && let Some(on) = self.lit(
                place,
                &format!("~ costs {mana} {change} to cast if it targets"),
            )
        {
            return self
                .one_of(targets, false, &on)
                .into_iter()
                .map(|(on, _)| on)
                .collect();
        }
        for on in &starts {
            let Some(per) = body.get("per") else {
                found.extend(self.lit(on, &format!("{mana} {change} to cast")));
                continue;
            };
            // So much for each, with the factor in the mana: "{2} less to cast for each creature that died this turn".
            let (by, of) = match per.get("Times") {
                Some(times) if times["by"].is_u64() => (times["by"].as_u64(), &times["of"]),
                _ => (Some(1), per),
            };
            if mana == "{1}"
                && let Some(by) = by
                && let Some(on) = self.lit(on, &format!("{{{by}}} {change} to cast"))
            {
                for on in self.for_each(std::slice::from_ref(of), &on) {
                    found.push(on);
                }
            }
            if mana == "{1}"
                && let Some(on) = self.lit(on, &format!("{{x}} {change} to cast , where x is"))
            {
                for on in self.amount(per, &on) {
                    found.push(on);
                }
            }
        }
        found
    }
}
