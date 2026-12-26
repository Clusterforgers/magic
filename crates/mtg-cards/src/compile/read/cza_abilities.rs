//! cza: abilities on the stack and what they come from ("activated or triggered ability you control from an artifact
//! source"), and a player the game picks ("choose an opponent at random").

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

impl Script<'_> {
    /// "Activated or triggered ability you control from an artifact source".
    pub(super) fn abilities_of(
        &self,
        sel: &[Value],
        many: bool,
        place: &Place,
    ) -> Vec<(Place, Vec<String>)> {
        let used = json!({ "Ability": "Activated" });
        let set_off = json!({ "Ability": "Triggered" });
        let kinds = |item: &Value| -> Option<&'static [&'static str]> {
            let parts = list(item, "AnyOf");
            let has = |part: &Value| parts.contains(part);
            if *item == used {
                Some(&["activated"])
            } else if *item == set_off {
                Some(&["triggered"])
            } else if has(&used) && has(&set_off) && parts.len() == 2 {
                Some(&["activated or triggered"])
            } else if has(&used) && has(&set_off) && has(&json!("Spell")) && parts.len() == 3 {
                Some(&["spell or", "spell , activated ability , or triggered"])
            } else {
                None
            }
        };
        let Some((at, heads)) =
            (sel.iter().enumerate()).find_map(|(at, item)| kinds(item).map(|heads| (at, heads)))
        else {
            return Vec::new();
        };
        let mut rest = sel.to_vec();
        rest.remove(at);
        // Abilities are nowhere but on the stack.
        rest.retain(|item| *item != json!({ "In": "Stack" }));
        let noun = if many { "abilities" } else { "ability" };
        heads
            .iter()
            .filter(|head| !many || !head.starts_with("spell"))
            .filter_map(|head| self.lit(place, &format!("{head} {noun}")))
            .flat_map(|on| self.of_abilities(&rest, many, &on))
            .map(|on| (on, vec!["ability".to_owned()]))
            .collect()
    }

    /// Whose abilities they are and what they come from, in any order.
    fn of_abilities(&self, items: &[Value], many: bool, place: &Place) -> Vec<Place> {
        if items.is_empty() {
            return vec![place.clone()];
        }
        let mut found = Vec::new();
        for (at, item) in items.iter().enumerate() {
            let mut rest = items.to_vec();
            rest.remove(at);
            let ends = match item.get("FromSource").and_then(Value::as_array) {
                Some(source) => self.out_of_a_source(source, place),
                None => self.clause(item, many, place),
            };
            for on in ends {
                found.extend(self.of_abilities(&rest, many, &on));
            }
        }
        found
    }

    /// "From an artifact source", "from another legendary source that's not a commander".
    fn out_of_a_source(&self, source: &[Value], place: &Place) -> Vec<Place> {
        let mut rest = source.to_vec();
        let other = rest.iter().position(|item| item == "Other");
        let articles: &[&str] = if let Some(at) = other {
            rest.remove(at);
            &["from another"]
        } else {
            &["from a", "from an"]
        };
        let not_one = json!({ "Not": "Commander" });
        let leads = rest.iter().position(|item| *item == not_one);
        if let Some(at) = leads {
            rest.remove(at);
        }
        let word = |item: &Value| -> Option<String> {
            let of = |item: &Value| {
                let (key, name) = entry(item)?;
                ["Type", "Supertype", "Color", "Subtype"]
                    .contains(&key)
                    .then(|| name.as_str().map(str::to_lowercase))?
            };
            match item.get("Not") {
                Some(not) => (not.get("Subtype").is_none())
                    .then(|| of(not))?
                    .map(|word| format!("non{word}")),
                None => of(item),
            }
        };
        let words: Option<Vec<String>> = rest.iter().map(word).collect();
        let Some(words) = words else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for on in articles
            .iter()
            .filter_map(|article| self.lit(place, article))
        {
            let mut on = Some(on);
            for word in &words {
                on = on.and_then(|on| self.lit(&on, word));
            }
            on = on.and_then(|on| self.lit(&on, "source"));
            if leads.is_some() {
                on = on.and_then(|on| self.lit(&on, "that's not a commander"));
            }
            found.extend(on);
        }
        found
    }

    /// "Choose an opponent at random": a choice the game makes, said as a step.
    pub(super) fn choose_at_random(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(mut owed) = Self::owes(body) else {
            return Vec::new();
        };
        owed.random = true;
        let mut found = Vec::new();
        for on in self.doing(&owed.who, "choose", place) {
            for (mut on, _) in self.choice(&owed, &on) {
                on.did = vec![owed.name.clone()];
                found.push(on);
            }
        }
        found
    }

    /// "Unattach all Equipment from target creature".
    pub(super) fn unattach_all(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let sel = list(&body["what"], "Each");
        let known = sel.len() == 2 && sel.contains(&json!({ "Subtype": "Equipment" }));
        let on_it = sel.iter().find_map(|item| item.get("AttachedTo"));
        let (Some(on_it), true) = (on_it, known && Self::fields(body, &["what"]).is_some()) else {
            return found;
        };
        for on in self.doing(&super::clx_names::you(), "unattach", place) {
            if let Some(on) = self.lit(&on, "all equipment from") {
                found.extend(Self::places(self.object(plain(on_it), &on)));
            }
        }
        found
    }

    /// "~ attacks that player this combat if able".
    pub(super) fn must_attack(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let must = &body["rule"]["MustAttackPlayers"];
        let time = match body["duration"].as_str() {
            Some("UntilEndOfCombat") => "this combat if able",
            Some("UntilEndOfTurn") => "this turn if able",
            _ => return found,
        };
        if Self::fields(body, &["rule", "duration"]).is_none()
            || Self::fields(must, &["who", "players"]).is_none()
        {
            return found;
        }
        for (on, many) in self.object(plain(&must["who"]), place) {
            let bare = many || on.have;
            let Some(on) = self.lit(&on, if bare { "attack" } else { "attacks" }) else {
                continue;
            };
            for (on, _) in self.player(&must["players"], &on) {
                found.extend(self.lit(&on, time));
            }
        }
        found
    }
}
