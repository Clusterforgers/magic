//! czb: plain statements about what a thing or a player can't do or has to: "your opponents can't activate abilities of
//! artifacts", "enchanted permanent's activated abilities can't be activated", "enchanted creature must be blocked if
//! able", and two conditions they stand under.

use serde_json::{Value, json};

use super::clx_steps::{entry, list};
use super::clx_text::{Place, words_of};
use super::clx_toward::Script;

/// The thing a rule is about: a group of the one thing the source is attached to is that thing.
fn host(who: &Value) -> Value {
    let attached = json!({ "Is": "Attached" });
    match list(who, "Each") {
        [one] if *one == attached => json!("Attached"),
        [kind, one] if *one == attached && kind.get("Type").is_some() => json!("Attached"),
        _ => who.clone(),
    }
}

/// Whether a group is of every spell and every ability that can be countered.
fn every_ability(body: &Value) -> bool {
    let [any] = list(body, "Each") else {
        return false;
    };
    let kinds = list(any, "AnyOf");
    kinds.len() == 3
        && [
            json!("Spell"),
            json!({ "Ability": "Activated" }),
            json!({ "Ability": "Triggered" }),
        ]
        .iter()
        .all(|kind| kinds.contains(kind))
}

impl Script<'_> {
    /// The players or things a statement is about, and whether they are several.
    fn stated_of(&self, who: &Value, place: &Place) -> Vec<(Place, bool)> {
        let words: &[(&str, bool)] = match who.as_str() {
            Some("EachPlayer") => &[("players", true)],
            Some("Opponents") => &[("your opponents", true), ("each opponent", false)],
            Some("You") => &[("you", true)],
            _ => &[],
        };
        if !words.is_empty() {
            let after = words
                .iter()
                .filter_map(|(words, many)| Some((self.lit(place, words)?, *many)));
            return after.collect();
        }
        if who.get("ControllerOf").is_some() {
            return self.player(who, place);
        }
        let who = host(who);
        if let Some(sel) = who.get("Each").and_then(Value::as_array) {
            return self
                .group(sel, true, place)
                .into_iter()
                .map(|(on, _)| (on, true))
                .collect();
        }
        self.object(&who, place)
    }

    /// A statement of a rule or a static ability without its condition.
    pub(super) fn stated(&self, kind: &str, body: &Value, place: &Place) -> Vec<Place> {
        let worded = self.worded("ability", &json!({ kind: body }), place);
        if !worded.is_empty() {
            return worded;
        }
        match kind {
            "Rule" if Self::fields(body, &["rule"]).is_some() => {
                self.stated_rule(&body["rule"], place)
            }
            "Static" if Self::fields(body, &["affected", "mods"]).is_some() => {
                let [one] = list(body, "mods") else {
                    return Vec::new();
                };
                let words = if *one == json!("DoesntUntap") {
                    ["doesn't untap during its controller's untap step"; 2]
                } else if *one == json!({ "CantAttackYou": "Both" }) {
                    ["can't attack you or planeswalkers you control"; 2]
                } else {
                    return Vec::new();
                };
                let who = host(&body["affected"]);
                if who.get("Each").is_some() {
                    return Vec::new();
                }
                self.object(&who, place)
                    .into_iter()
                    .filter_map(|(on, _)| self.lit(&on, words[0]))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// The statement of one rule of the game.
    fn stated_rule(&self, rule: &Value, place: &Place) -> Vec<Place> {
        let Some((kind, body)) = entry(rule) else {
            return Vec::new();
        };
        let after = |who: &Value, words: &str| -> Vec<Place> {
            self.stated_of(who, place)
                .into_iter()
                .filter_map(|(on, _)| self.lit(&on, words))
                .collect()
        };
        match kind {
            "LifeTotalCantChange" if *body == json!("You") => self
                .lit(place, "your life total can't change")
                .into_iter()
                .collect(),
            "CantBeCountered" if every_ability(body) => self
                .lit(place, "spells and abilities can't be countered")
                .into_iter()
                .collect(),
            "CantCastSpells" if Self::fields(body, &["who"]).is_some() => {
                after(&body["who"], "can't cast spells")
            }
            "PlayersHave"
                if Self::fields(body, &["who", "keyword"]).is_some() && body["who"] == "You" =>
            {
                let from = match list(&body["keyword"], "Protection") {
                    [one] if *one == json!("ChosenName") => "the chosen card name",
                    [one] if *one == json!({ "ControlledBy": "Opponents" }) => {
                        "each of your opponents"
                    }
                    _ => return Vec::new(),
                };
                self.lit(place, &format!("you have protection from {from}"))
                    .into_iter()
                    .collect()
            }
            "CantDraw" => after(body, "can't draw cards"),
            "CantGainLife" => after(body, "can't gain life"),
            "Combat" if Self::fields(body, &["who", "quirk"]).is_some() => {
                let quirk = &body["quirk"];
                if *quirk == json!({ "MustBeBlocked": "AtLeastOne" }) {
                    return after(&body["who"], "must be blocked if able");
                }
                if *quirk != json!({ "MustBeBlocked": "Every" }) {
                    return Vec::new();
                }
                let on = self.lit(place, "all creatures able to block");
                on.map_or_else(Vec::new, |on| self.object(&host(&body["who"]), &on))
                    .into_iter()
                    .filter_map(|(on, _)| self.lit(&on, "do so"))
                    .collect()
            }
            "MustBlockAttacker" if Self::fields(body, &["who", "attacker"]).is_some() => {
                let Some(on) = self.lit(place, "all") else {
                    return Vec::new();
                };
                let mut found = Vec::new();
                for (on, _) in self.group(list(&body["who"], "Each"), true, &on) {
                    let Some(on) = self.lit(&on, "able to block") else {
                        continue;
                    };
                    for (on, _) in self.object(&host(&body["attacker"]), &on) {
                        found.extend(self.lit(&on, "do so"));
                    }
                }
                found
            }
            "Cant" if Self::fields(body, &["who", "action"]).is_some() => {
                self.stated_ban(&body["who"], &body["action"], place)
            }
            _ => Vec::new(),
        }
    }

    /// What a thing or a player can't do.
    fn stated_ban(&self, who: &Value, action: &Value, place: &Place) -> Vec<Place> {
        let one = host(who);
        let thing = one == "Attached" || one == "This";
        let words = match action.as_str() {
            Some("Sacrifice") if thing => "can't be sacrificed",
            Some("Crew") if thing => "can't crew vehicles",
            _ if thing
                && *action == json!({ "BeAttachedBy": [{ "Subtype": "Aura" }, "Other"] }) =>
            {
                "can't be enchanted by other auras"
            }
            _ => "",
        };
        let mut found = Vec::new();
        if !words.is_empty() {
            for (on, _) in self.object(&one, place) {
                found.extend(self.lit(&on, words));
            }
            return found;
        }
        if thing && *action == json!({ "Activate": [] }) {
            for on in self.owner(&one, place) {
                found.extend(self.lit(
                    &on,
                    "activated abilities can't be activated unless they're mana abilities",
                ));
            }
            return found;
        }
        if *who == json!("Defending") && *action == json!({ "Cast": {} }) {
            return self
                .lit(place, "defending player can't cast spells")
                .into_iter()
                .collect();
        }
        if let Some(cast) = action.get("Cast")
            && Self::fields(cast, &["filter"]).is_some()
            && let filter @ [_, ..] = list(cast, "filter")
            && !thing
        {
            let mut spells = filter.to_vec();
            if !spells.contains(&json!("Spell")) {
                spells.push(json!("Spell"));
            }
            for (on, _) in self.stated_of(who, place) {
                if let Some(on) = self.lit(&on, "can't cast") {
                    found.extend(self.group(&spells, true, &on).into_iter().map(|(on, _)| on));
                }
            }
            return found;
        }
        let Some(banned) = action.get("ActivateKind") else {
            return found;
        };
        let every =
            Self::fields(banned, &["kind", "sources"]).is_some() && banned["kind"] == "Every";
        let (true, sources) = (every, list(banned, "sources")) else {
            return found;
        };
        if let [source] = sources
            && *who == json!("EachPlayer")
            && let Some(of) = source.get("Is")
        {
            for on in self.owner(of, place) {
                found.extend(self.lit(&on, "activated abilities can't be activated"));
            }
        } else if who.is_string() && !thing {
            for (on, _) in self.stated_of(who, place) {
                if let Some(on) = self.lit(&on, "can't activate abilities of") {
                    found.extend(self.group(sources, true, &on).into_iter().map(|(on, _)| on));
                }
            }
        }
        found
    }

    /// "You have at least 10 life more than your starting life total", "at least one creature is blocking ~", "an
    /// Equipment named ... is attached to a creature you control".
    pub(super) fn life_or_named(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let compared = &condition["Compare"];
        if Self::fields(compared, &["left", "op", "right"]).is_none() || compared["op"] != "Ge" {
            return found;
        }
        let more = list(&compared["right"], "Sum");
        if compared["left"] == json!({ "Life": "You" })
            && let [start, number] = more
            && *start == json!({ "StartingLife": "You" })
            && number.is_u64()
        {
            for (head, tail) in [
                (
                    "you have at least",
                    "life more than your starting life total",
                ),
                (
                    "your life total is at least",
                    "greater than your starting life total",
                ),
            ] {
                if let Some(on) = self.lit(place, &format!("{head} {number} {tail}")) {
                    found.push(on);
                }
            }
        }
        let mine = json!({ "Each": [{ "Type": "Creature" }, { "ControlledBy": "You" }] });
        let counted = list(&compared["left"], "Count");
        if compared["right"] == json!(1)
            && counted.len() == 2
            && counted.contains(&json!({ "Type": "Creature" }))
            && counted.contains(&json!({ "Blocks": "This" }))
        {
            found.extend(self.lit(place, "at least one creature is blocking ~"));
        }
        let named = counted.iter().find_map(|item| item.get("Named")?.as_str());
        if compared["right"] == json!(1)
            && counted.len() == 3
            && counted.contains(&json!({ "Subtype": "Equipment" }))
            && counted.contains(&json!({ "AttachedTo": mine }))
            && let Some(name) = named
        {
            let words = format!("an Equipment named {name} is attached to a creature you control");
            found.extend(self.lit(place, &words_of(&words).join(" ")));
        }
        found
    }
}
