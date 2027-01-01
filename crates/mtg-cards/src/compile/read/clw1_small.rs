//! clw1: a spell its player doesn't own, cards exiled again and known by both exiles, a group that is named as the first
//! step changes it, a card another player exiles face down, and "X can't be 0" behind an ability whose cost pays X.

use serde_json::{Value, json};

use super::clx_names::{plain, someone, you};
use super::clx_steps::{entry, list, who};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

impl Script<'_> {
    /// "Whenever a player casts a spell they don't own": what is asked of the spell as it is cast is a clause of the event.
    pub(super) fn casts_what_is(&self, when: &Value, asked: &Value, place: &Place) -> Vec<Place> {
        let body = &asked["Matches"];
        let sel = list(body, "selector");
        if *when != json!({ "SpellCast": {} })
            || Self::fields(asked, &["Matches"]).is_none()
            || Self::fields(body, &["subject", "selector"]).is_none()
            || body["subject"] != "Triggering"
            || sel.is_empty()
        {
            return Vec::new();
        }
        self.lit(place, "a player casts a spell")
            .map_or_else(Vec::new, |on| self.clauses(sel, false, &on))
    }

    /// "Exile them again": cards an earlier step exiled, back from there.
    pub(super) fn exiles_again(&self, step: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(("Exile", body)) = entry(step) else {
            return found;
        };
        let what = plain(&body["what"]);
        let before = place.find(what, false).is_some_and(|index| {
            let said = &place.said[index];
            let exiled = |noun: &String| noun.starts_with("exiled ");
            !said.was.is_empty() && said.nouns.iter().any(exiled)
        });
        if !before || Self::fields(body, &["what", "as"]).is_none() {
            return found;
        }
        for on in self.doing(&you(), "exile", place) {
            for (on, _) in self.object(what, &on) {
                let on = self.lit(&on, "again");
                found.extend(on.map(|on| Self::told(std::slice::from_ref(step), on)));
            }
        }
        found
    }

    /// Cards under the name they have now together with names they had before, which is what "those cards" are: one that
    /// did not move keeps the old name.
    pub(super) fn by_old_names(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let parts = list(name, "Union");
        let Some(index) = place.said.iter().rposition(|said| !said.player) else {
            return Vec::new();
        };
        let said = &place.said[index];
        let all = parts.len() > 1
            && parts.iter().all(|part| said.is(part, true))
            && parts.iter().any(|part| said.is(part, false))
            && said.now.iter().all(|name| parts.contains(name));
        if all && said.many {
            let mut found = self.again(index, place);
            // "Under their owner's control" is of all of them.
            for said in found.iter_mut().filter_map(|(on, _)| on.said.last_mut()) {
                said.now.push(name.clone());
            }
            found
        } else {
            Vec::new()
        }
    }

    /// A group named for the steps after the first, which says what it is: "permanents you control with counters on them
    /// gain hexproof. Prevent all damage that would be dealt to those permanents".
    pub(super) fn named_group(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let [bind, change, ..] = effects else {
            return Vec::new();
        };
        let (bind, body) = (&bind["Bind"], &change["Continuous"]);
        let group = &bind["what"];
        let sel = list(group, "Each");
        // Cards and things named before have words of their own.
        let known = sel
            .iter()
            .any(|item| item.get("Is").is_some() || item.get("In").is_some());
        let (Some(name), false) = (bind.get("as"), sel.is_empty() || known) else {
            return Vec::new();
        };
        let name = json!({ "Bound": name });
        if Self::fields(bind, &["what", "as"]).is_none() || body.get("affected") != Some(&name) {
            return Vec::new();
        }
        let mut whole = change.clone();
        whole["Continuous"]["affected"] = group.clone();
        let mut found = Vec::new();
        for (count, mut on) in self.run(&[whole], place) {
            let Some(index) = on.find(group, false) else {
                continue;
            };
            on.said[index].now.push(name.clone());
            found.push((count + 1, on));
        }
        found
    }

    /// "Its controller looks at the top card of that opponent's library and exiles it face down": the card is for the
    /// player who exiled it to look at (CR 406.3b), and "they" is that player after.
    pub(super) fn another_hides(&self, step: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(("ExileTop", body)) = entry(step) else {
            return found;
        };
        let (Some(_), Some(holder), Some(name)) = (
            Self::fields(body, &["who", "as", "r406_held_by"]),
            body.get("r406_held_by").filter(|holder| **holder != you()),
            body.get("as"),
        ) else {
            return found;
        };
        let name = json!({ "Bound": name });
        let owner = who(body, "who");
        for on in self.doing(holder, "look", place) {
            let Some(on) = self.lit(&on, "at the top card of") else {
                continue;
            };
            let mut whose = self.owner(&owner, &on);
            // "That opponent" is the one player called so, whoever was named after.
            let called = |said: &Said| said.nouns.iter().any(|noun| noun == "opponent");
            let mut opponents = on.said.iter().filter(|said| called(said));
            if opponents.next().is_some_and(|said| said.is(&owner, false))
                && opponents.next().is_none()
            {
                whose.extend(self.lit(&on, "that opponent 's"));
            }
            for on in whose {
                let Some(mut on) = self.lit(&on, "library") else {
                    continue;
                };
                // Who looked is who exiles, and whom the next sentence is about.
                match on.find(holder, false) {
                    Some(index) => on = on.again(index),
                    None => on = on.saying(someone(holder, "player", false)),
                }
                for words in ["and exiles it face down", ", then exiles it face down"] {
                    let Some(mut on) = self.lit(&on, words) else {
                        continue;
                    };
                    on.zones.push((name.clone(), "Exile".to_owned()));
                    on.did.push("done".to_owned());
                    found.push(on.owned(&name, Some(&owner)).saying(Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns: vec!["card".to_owned(), "exiled card".to_owned()],
                        many: false,
                        player: false,
                    }));
                }
            }
        }
        found
    }

    /// "{2}{B}, Sacrifice X artifacts: .... X can't be 0.": the least X has a sentence of its own after the ability.
    pub(super) fn x_is_not_zero(&self, body: &Value, place: &Place) -> Vec<Place> {
        let end = ". x can't be 0";
        let least = json!({ "XAtLeast": 1 });
        let costs = super::czb_costs::costs(&body["cost"]);
        let rest: Vec<&Value> = costs.iter().filter(|cost| **cost != least).collect();
        if rest.len() + 1 != costs.len() || !self.words.join(" ").contains(end) {
            return Vec::new();
        }
        let mut body = body.clone();
        body["cost"] = json!(rest);
        let ends = self.activated(&body, place);
        ends.iter().filter_map(|on| self.lit(on, end)).collect()
    }
}
