//! cly: a step repeated for each of a group whose clause does not say "for each": the step is about the group itself
//! ("each creature you control deals 1 damage to that creature", "attach all Equipment you control to ~"), or about the
//! one thing named before ("sacrifice it at the beginning of the next end step").

use serde_json::{Value, json};

use super::clx_groups::owner_in;
use super::clx_names::{plain, you};
use super::clx_steps::{entry, mentions};
use super::clx_text::{Owed, Place, Said};
use super::clx_toward::Script;

/// The steps that hold others: said of a group, they would leave open what is done once for all of it.
const HOLDS: [&str; 8] = [
    "If",
    "May",
    "Pay",
    "OneOf",
    "Modal",
    "RepeatEach",
    "Reflexive",
    "Together",
];

impl Script<'_> {
    /// The steps for each of `over`, named `name`, where "for each" goes unsaid.
    pub(super) fn each_unsaid(
        &self,
        over: &Value,
        name: &Value,
        effects: &[Value],
        place: &Place,
    ) -> Vec<Place> {
        // A step that is not about it would be done once for each, which these words do not say.
        if effects.is_empty() || !effects.iter().all(|step| mentions(step, name)) {
            return Vec::new();
        }
        let here = Self::arrived(over, place);
        if let Some(index) = place.find(here.unwrap_or_else(|| plain(over)), false) {
            let said = &place.said[index];
            if said.many || said.player {
                return Vec::new();
            }
            let mut start = place.clone();
            start.said[index].now.push(name.clone());
            if here.is_some() {
                start.zones.push((name.clone(), "Graveyard".to_owned()));
                start = start.owned(name, super::clx_steps::known_owner(place, over).as_ref());
            }
            start.fresh = true;
            return self.steps(effects, &start);
        }
        let ([step], Some(bound), Some(sel)) = (
            effects,
            name.get("Bound").and_then(Value::as_str),
            over.get("Each").and_then(Value::as_array),
        ) else {
            return Vec::new();
        };
        if sel.is_empty() || entry(step).is_none_or(|(kind, _)| HOLDS.contains(&kind)) {
            return Vec::new();
        }
        let mut start = place.clone();
        start.owed.push(Owed {
            name: bound.to_owned(),
            from: over.clone(),
            count: json!(1),
            who: json!("You"),
            may: false,
            random: false,
            rest: None,
            every: true,
        });
        self.run(effects, &start)
            .into_iter()
            .filter(|(count, on)| *count == 1 && !on.owed.iter().any(|owed| owed.name == bound))
            .map(|(_, on)| on)
            .collect()
    }

    /// Each of a group in turn, where the step repeated for it names it first: "each creature you control", "all
    /// Equipment you control".
    pub(super) fn each_one(&self, at: usize, place: &Place) -> Vec<(Place, bool)> {
        let owed = &place.owed[at];
        let Some(sel) = owed.from.get("Each").and_then(Value::as_array) else {
            return Vec::new();
        };
        let name = json!({ "Bound": owed.name });
        let mut rest = place.clone();
        rest.owed.remove(at);
        let mut found = Vec::new();
        for (head, many) in [("each", false), ("all", true)] {
            let Some(on) = self.lit(&rest, head) else {
                continue;
            };
            for (on, nouns) in self.group(sel, many, &on) {
                let on = on.owned(&name, owner_in(sel)).saying(Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns,
                    many,
                    player: false,
                });
                found.push((on, many));
            }
        }
        found
    }

    /// The place after a step that adds what was just named to the ones named in the turns before: "those cards" of all
    /// of them after.
    pub(super) fn gathered(body: &Value, place: Place) -> Option<Place> {
        Self::fields(body, &["as", "what", "adds"])?;
        let name = json!({ "Bound": body.get("as")? });
        let index = place.find(plain(&body["what"]), false)?;
        if let Some(known) = place.find(&name, false) {
            return place.said[known].many.then_some(place);
        }
        let mut said = place.said[index].clone();
        said.now = vec![name];
        said.was = Vec::new();
        said.many = true;
        let mut place = place;
        place.said.insert(index, said);
        Some(place)
    }

    /// The place after the last turn of a repeated step: what one turn named is known no more, what every turn added to
    /// is all of them.
    pub(super) fn after_each(effects: &[Value], mut place: Place, before: &Place) -> Place {
        let known: Vec<&Value> = before.said.iter().flat_map(|said| &said.now).collect();
        let added: Vec<Value> = effects
            .iter()
            .filter_map(|step| step.get("Bind"))
            .filter(|bind| bind.get("adds") == Some(&json!(true)))
            .map(|bind| json!({ "Bound": bind["as"] }))
            .collect();
        place.said.retain(|said| {
            said.now.iter().any(|name| {
                known.contains(&name)
                    || added.contains(name)
                    || name.get("Target").is_some()
                    || *name == you()
                    || name == "This"
            })
        });
        place
    }
}
