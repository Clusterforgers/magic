//! clw1: one of each kind: "chooses a permanent they control of each permanent type and sacrifices the rest", "choose from
//! among the permanents that player controls an artifact, a creature, and a land", "for each nonland card type, you may
//! cast a spell of that type from among the exiled cards". The data has a step for each type; the words name all of them
//! at once only when none is missing and none is there twice.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{list, who};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// The card types a permanent can have (CR 110.4).
const PERMANENT: [&str; 6] = [
    "Artifact",
    "Battle",
    "Creature",
    "Enchantment",
    "Land",
    "Planeswalker",
];

/// The card types but land (CR 205.2a) that a card of a deck can have.
const NONLAND: [&str; 8] = [
    "Artifact",
    "Battle",
    "Creature",
    "Enchantment",
    "Instant",
    "Kindred",
    "Planeswalker",
    "Sorcery",
];

/// Whether the types are those of the list, each once.
fn all_of(types: &[String], all: &[&str]) -> bool {
    types.len() == all.len() && all.iter().all(|kind| types.iter().any(|one| one == kind))
}

/// The one card type a group asks for and its other qualities.
fn typed(sel: &[Value]) -> Option<(String, Vec<Value>)> {
    let at = sel.iter().position(|item| item.get("Type").is_some())?;
    let mut rest = sel.to_vec();
    let kind = rest.remove(at)["Type"].as_str()?.to_owned();
    let alone = rest.iter().all(|item| item.get("Type").is_none());
    alone.then_some((kind, rest))
}

/// A choice of one of each of several types out of one group.
struct Picks {
    /// Who chooses.
    who: Value,
    /// The group without the types.
    base: Vec<Value>,
    /// The types in the order they are chosen.
    types: Vec<String>,
    /// The name of each that is chosen.
    names: Vec<Value>,
}

impl Picks {
    /// The choices the steps begin with, two or more.
    fn of(effects: &[Value]) -> Option<Picks> {
        let mut picks: Option<Picks> = None;
        for choose in effects.iter().map_while(|step| step.get("Choose")) {
            Script::fields(choose, &["who", "from", "as"])?;
            let (kind, base) = typed(list(&choose["from"], "Each"))?;
            let name = json!({ "Bound": choose.get("as")? });
            match &mut picks {
                None => {
                    picks = Some(Picks {
                        who: who(choose, "who"),
                        base,
                        types: vec![kind],
                        names: vec![name],
                    });
                }
                Some(picks) => {
                    let same = picks.who == who(choose, "who") && picks.base == base;
                    if !same || picks.types.contains(&kind) || picks.names.contains(&name) {
                        return None;
                    }
                    picks.types.push(kind);
                    picks.names.push(name);
                }
            }
        }
        picks.filter(|picks| picks.types.len() > 1)
    }

    /// The group without those chosen.
    fn rest(&self) -> Vec<Value> {
        let chosen = self.names.iter();
        let not = chosen.map(|name| json!({ "Not": { "Is": name } }));
        self.base.iter().cloned().chain(not).collect()
    }

    /// The name all that are chosen are added to by the step after the choices.
    fn gathered(&self, after: &[Value]) -> Option<Value> {
        let step = after.first()?;
        let name = step["Bind"].get("as")?;
        let all = json!({ "Bind": { "what": { "Union": self.names }, "as": name, "adds": true } });
        (*step == all).then(|| json!({ "Bound": name }))
    }
}

impl Script<'_> {
    /// One of each type chosen by one player, with what the words say of the rest.
    pub(super) fn one_of_each(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let Some(picks) = Picks::of(effects).filter(|_| place.owed.is_empty()) else {
            return Vec::new();
        };
        let count = picks.types.len();
        let mut found = Vec::new();
        let after = &effects[count..];
        let rest = picks.rest();
        let sacrificed = json!({ "Sacrifice": {
            "who": picks.who, "filter": rest, "count": { "Count": rest },
        } });
        if all_of(&picks.types, &PERMANENT) && after.first() == Some(&sacrificed) {
            for on in self.doing(&picks.who, "choose", place) {
                for (on, _) in self.one_of(&picks.base, false, &on) {
                    let Some(on) = self.lit(&on, "of each permanent type") else {
                        continue;
                    };
                    let joints = ["and", ", then"].iter();
                    let ends = joints.filter_map(|joint| self.lit(&on, joint));
                    for on in ends.flat_map(|on| self.doing(&picks.who, "sacrifice", &on)) {
                        found.extend(self.lit(&on, "the rest").map(|on| (count + 1, on)));
                    }
                }
            }
        }
        if let Some(all) = picks.gathered(after) {
            found.extend(
                self.all_from_among(&picks, &all, place)
                    .into_iter()
                    .map(|on| (count + 1, on)),
            );
        }
        found
    }

    /// "Choose from among the permanents that player controls an artifact, a creature, and a land", known as `all` after.
    fn all_from_among(&self, picks: &Picks, all: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        for on in self.doing(&picks.who, "choose", place) {
            let Some(on) = self.lit(&on, "from among the") else {
                continue;
            };
            for (on, _) in self.group(&picks.base, true, &on) {
                let Some(on) = self.each_named(&picks.types, &on) else {
                    continue;
                };
                found.push(on.saying(Said {
                    now: vec![all.clone()],
                    was: Vec::new(),
                    nouns: vec!["chosen permanent".to_owned()],
                    many: true,
                    player: false,
                }));
            }
        }
        found
    }

    /// "An artifact, a creature, and a land": one of each type, in the order they are chosen.
    fn each_named(&self, types: &[String], place: &Place) -> Option<Place> {
        let mut on = place.clone();
        for (at, kind) in types.iter().enumerate() {
            let joint = match (at, types.len()) {
                (0, _) => "",
                (1, 2) => "and ",
                (at, all) if at + 1 == all => ", and ",
                _ => ", ",
            };
            let kind = kind.to_lowercase();
            let article = if kind.starts_with(['a', 'e', 'i']) {
                "an"
            } else {
                "a"
            };
            on = self.lit(&on, &format!("{joint}{article} {kind}"))?;
        }
        Some(on)
    }

    /// "Each player sacrifices all other nonland permanents they control": all but those the steps before chose.
    pub(super) fn sacrifices_all_other(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let filter = list(body, "filter");
        let counted = json!({ "Count": filter });
        if Self::fields(body, &["who", "filter", "count"]).is_none()
            || body.get("count") != Some(&counted)
        {
            return found;
        }
        let spared = |item: &Value| item.get("Not").and_then(|not| not.get("Is")).cloned();
        let [spared_one] = &filter.iter().filter_map(spared).collect::<Vec<_>>()[..] else {
            return found;
        };
        // "Other" is than what was named last.
        let last = place.said.iter().rev().find(|said| !said.player);
        if !last.is_some_and(|said| said.many && said.is(spared_one, false)) {
            return found;
        }
        let by = who(body, "who");
        let mut group: Vec<Value> = filter
            .iter()
            .filter(|item| spared(item).is_none() && item.get("ControlledBy") != Some(&by))
            .cloned()
            .collect();
        group.push(json!({ "ControlledBy": by }));
        for on in self.doing(&by, "sacrifice", place) {
            if let Some(on) = self.lit(&on, "all other") {
                found.extend(self.group(&group, true, &on).into_iter().map(|(on, _)| on));
            }
        }
        found
    }

    /// "Until end of turn, for each nonland card type, you may cast a spell of that type from among the exiled cards
    /// without paying its mana cost": a permission for one spell of each type.
    pub(super) fn casts_one_of_each(
        &self,
        effects: &[Value],
        place: &Place,
    ) -> Vec<(usize, Place)> {
        let mut types = Vec::new();
        let mut shared: Option<Value> = None;
        for step in effects {
            let permission = &step["Rule"]["rule"]["MayCast"];
            let Some((kind, rest)) = typed(&spells(permission)) else {
                break;
            };
            let mut same = step.clone();
            same["Rule"]["rule"]["MayCast"]["what"] = json!(rest);
            if types.contains(&kind) || shared.as_ref().is_some_and(|known| *known != same) {
                break;
            }
            types.push(kind);
            shared = Some(same);
        }
        let Some(shared) = shared.filter(|_| all_of(&types, &NONLAND)) else {
            return Vec::new();
        };
        let only = &shared["Rule"]["rule"]["MayCast"]["only"];
        let whole = json!({ "Rule": {
            "rule": { "MayCast": {
                "what": [], "from": "Exile", "free": true, "only": only, "limit": 1,
            } },
            "duration": "UntilEndOfTurn",
        } });
        if only.is_null() || shared != whole {
            return Vec::new();
        }
        let head = "until end of turn , for each nonland card type ,";
        let mut found = Vec::new();
        for on in self
            .lit(place, head)
            .iter()
            .flat_map(|on| self.may(&you(), on))
        {
            let Some(on) = self.lit(&on, "cast a spell of that type from among") else {
                continue;
            };
            for (on, _) in self.object(only, &on) {
                if let Some(mut on) = self.lit(&on, "without paying its mana cost") {
                    on.doer = None;
                    on.closed = true;
                    found.push((types.len(), on));
                }
            }
        }
        found
    }
}

/// The qualities of the spells a permission is for; that they are no lands says nothing, as a land is never cast.
fn spells(permission: &Value) -> Vec<Value> {
    let mut all = list(permission, "what").to_vec();
    all.retain(|item| *item != json!({ "Not": { "Type": "Land" } }));
    all
}

/// The sentences of "During each of your turns, you may play a land and cast a permanent spell of each permanent type from
/// your graveyard.", one for the land and one for each type a spell can have.
pub(crate) fn of_each_type(text: &str) -> Option<Vec<String>> {
    let (head, tail) =
        text.cut_once("play a land and cast a permanent spell of each permanent type")?;
    let who = head.strip_prefix("During each of your turns, ")?;
    let once = |deed: &str| format!("Once during each of your turns, {who}{deed}{tail}");
    let spells = PERMANENT
        .iter()
        .filter(|kind| **kind != "Land")
        .map(|kind| {
            let kind = kind.to_lowercase();
            let article = if kind.starts_with(['a', 'e']) {
                "an"
            } else {
                "a"
            };
            once(&format!("cast {article} {kind} spell"))
        });
    Some(std::iter::once(once("play a land")).chain(spells).collect())
}
