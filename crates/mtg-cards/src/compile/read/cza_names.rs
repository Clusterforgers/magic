//! cza: things a clause names by where they lie or by what they were said to be: "it from your graveyard", "their
//! graveyard", "creatures on the battlefield", the card an event put into a zone, a target's controller known by its
//! kind, and an X said a second time.

use serde_json::{Value, json};

use super::clx_names::{names_player, plain, you};
use super::clx_steps::list;
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// The name of the value an X had in a sentence before.
const X_BEFORE: &str = "x before";

/// The zones a clause names by whose they are, with their words.
const OWNED: [(&str, &str); 3] = [
    ("Hand", "hand"),
    ("Graveyard", "graveyard"),
    ("Library", "library"),
];

/// The words for what the card is attached to, with the noun of each.
const HOSTS: [(&str, &str); 6] = [
    ("enchanted creature", "creature"),
    ("equipped creature", "creature"),
    ("enchanted permanent", "permanent"),
    ("enchanted land", "land"),
    ("enchanted artifact", "artifact"),
    ("fortified land", "land"),
];

/// The zone the object an event is about lies in once it happened.
pub(super) fn event_zone(when: &Value) -> Option<&str> {
    let when = when.get("Batch").unwrap_or(when);
    if when.get("Discarded").is_some() {
        return Some("Graveyard");
    }
    when.get("ZoneChange")?.get("to")?.as_str()
}

/// The place after "you discard a card", for steps that ask that it lies in your graveyard: another zone it went to
/// instead leaves them nothing, which "from your graveyard" says.
pub(super) fn discarded(place: Place, body: &Value) -> Place {
    let when = body["when"].get("Batch").unwrap_or(&body["when"]);
    let there = json!({ "Arrived": { "of": "Triggering", "zone": "Graveyard" } });
    let asks = list(body, "effects")
        .iter()
        .any(|step| super::clx_steps::mentions(step, &there));
    if when["Discarded"]["by"] != "You" || !asks {
        return place;
    }
    place
        .owned(&json!("Triggering"), Some(&you()))
        .owned(&there, Some(&you()))
}

impl Script<'_> {
    /// The object an `Arrived` names, when the zone it asks for is the one that object is known to have gone to: "exile
    /// it" of a creature that died.
    pub(super) fn arrived<'v>(name: &'v Value, place: &Place) -> Option<&'v Value> {
        let arrived = name.get("Arrived")?;
        let of = arrived.get("of")?;
        let zone = arrived.get("zone")?.as_str()?;
        let known = place.zones.iter().rev().find(|(known, _)| known == of)?;
        (known.1 == zone && place.find(of, true).is_some()).then_some(of)
    }

    /// The several a selector names by "is" and by a kind each of them was chosen by: "those creatures", "the chosen
    /// permanents".
    pub(super) fn just_that(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let sel = list(name, "Each");
        let Some(of) = sel.iter().find_map(|item| item.get("Is")) else {
            return Vec::new();
        };
        let Some(index) = place.find(plain(of), false) else {
            return Vec::new();
        };
        let said = &place.said[index];
        let kinds = |item: &Value| {
            let kind = item.get("Type").and_then(Value::as_str);
            kind.is_some_and(|kind| said.nouns.first() == Some(&kind.to_lowercase()))
        };
        let same = sel.len() == 2 && sel.iter().any(kinds) && said.many && plain(of).is_object();
        if same && plain(of).get("Bound").is_some() {
            return self.again(index, place);
        }
        Vec::new()
    }

    /// The places after "from your graveyard" behind a card known to lie there.
    pub(super) fn out_of_its_zone(
        &self,
        name: &Value,
        found: &[(Place, bool)],
    ) -> Vec<(Place, bool)> {
        let name = plain(name);
        let mut more = Vec::new();
        for (on, many) in found {
            let zone = on.zones.iter().rev().find(|(known, _)| known == name);
            if zone.is_none_or(|(_, zone)| zone != "Graveyard") {
                continue;
            }
            let Some(from) = self.lit(on, "from") else {
                continue;
            };
            let owner = on.owners.iter().find(|(known, _)| known == name);
            let owner = owner.map(|(_, owner)| owner.clone());
            for after in owner.map_or_else(Vec::new, |owner| self.owner(&owner, &from)) {
                if let Some(mut end) = self.lit(&after, "graveyard") {
                    end.said.clone_from(&on.said);
                    more.push((end, *many));
                }
            }
        }
        more
    }

    /// "Their graveyard", "your hand", "all graveyards": every card of a zone, named as the zone.
    pub(super) fn whole_zone(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let sel = list(name, "Each");
        let zone = sel.iter().find_map(|item| item.get("In")?.as_str());
        let Some((_, word)) = OWNED.iter().find(|(known, _)| Some(*known) == zone) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        if sel.len() == 1 && *word == "graveyard" {
            found.extend(self.lit(place, "all graveyards"));
        }
        let owner = sel.iter().find_map(|item| item.get("OwnedBy"));
        let player = |name: &Value| names_player(name) || name.get("Target").is_some();
        if let Some(owner) = owner.filter(|owner| sel.len() == 2 && player(owner)) {
            for on in self.owner(owner, place) {
                found.extend(self.lit(&on, word));
            }
        }
        found.into_iter().map(|on| (on, true)).collect()
    }

    /// The groups with "on the battlefield" said of them, which every permanent is.
    pub(super) fn on_the_battlefield(
        &self,
        sel: &[Value],
        zone: &Value,
        found: &mut Vec<(Place, Vec<String>)>,
    ) {
        let elsewhere = sel
            .iter()
            .any(|item| item == "Spell" || item == "Suspended" || item.get("Ability").is_some());
        if zone != "Battlefield" || elsewhere {
            return;
        }
        let more: Vec<_> = found
            .iter()
            .filter_map(|(on, nouns)| Some((self.lit(on, "on the battlefield")?, nouns.clone())))
            .collect();
        found.extend(more);
    }

    /// Who controls a target the clause chose by whose it is: "target creature you control" is yours.
    pub(super) fn known_controller(&self, who: &Value) -> Option<Value> {
        let index = who.get("ControllerOf")?.get("Target")?.as_u64()?;
        let spec = self.targets.get(usize::try_from(index).ok()?)?;
        let holder = list(&spec["what"], "Object")
            .iter()
            .find_map(|item| item.get("ControlledBy"))?;
        let one = *holder == you() || holder == "Triggering" || holder.get("Target").is_some();
        one.then(|| holder.clone())
    }

    /// The place with an X that was said to be this amount: the next one in the ability is the same.
    pub(super) fn x_was(mut place: Place, amount: &Value) -> Place {
        place.lets.retain(|(name, _)| name != X_BEFORE);
        place.lets.push((X_BEFORE.to_owned(), amount.clone()));
        place
    }

    /// Whether X is known to be this amount from a sentence before.
    pub(super) fn x_is(place: &Place, amount: &Value) -> bool {
        place
            .lets
            .iter()
            .any(|(name, known)| name == X_BEFORE && known == amount)
    }

    /// The host an ability's condition was said of, which "it" may mean in its steps: named after the card, with nothing
    /// named by the event.
    pub(super) fn host_said(&self, from: usize, place: Place) -> Place {
        let words = self.words[from.min(place.at)..place.at].join(" ");
        // The card named after its host is what "it" means then.
        let host = HOSTS.iter().find(|(host, _)| {
            let at = words.rfind(host);
            at.is_some_and(|at| !words[at..].contains('~'))
        });
        let Some((_, noun)) = host else {
            return place;
        };
        if place
            .said
            .iter()
            .any(|said| !said.player && !said.is(&json!("This"), false))
        {
            return place;
        }
        place.saying(Said {
            now: vec![json!("Attached")],
            was: Vec::new(),
            nouns: vec![(*noun).to_owned(), "permanent".to_owned()],
            many: false,
            player: false,
        })
    }
}
