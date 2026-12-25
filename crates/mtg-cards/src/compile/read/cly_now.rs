//! cly: a card cast while an ability resolves ("you may cast it without paying its mana cost", "you may cast a sorcery
//! spell from your hand ..."), and the exile that waits for the spell instead of the graveyard ("if that spell would be
//! put into your graveyard, exile it instead").

use serde_json::{Value, json};

use super::clx_groups::owner_in;
use super::clx_names::{plain, you};
use super::clx_steps::{list, who};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// The cards a step before milled, exiled or showed, when a selector only asks that they still lie there.
fn shown<'v>(name: &'v Value, place: &Place) -> Option<&'v Value> {
    let sel = name.get("Each")?.as_array()?;
    let is = sel.iter().find_map(|item| item.get("Is"))?;
    let zones = |item: &Value| {
        list(item, "AnyOf").len() == 2
            && [json!({ "In": "Graveyard" }), json!({ "In": "Exile" })]
                .iter()
                .all(|zone| list(item, "AnyOf").contains(zone))
    };
    let plain = sel.iter().all(|item| {
        item.get("Is").is_some()
            || zones(item)
            || item
                .get("In")
                .and_then(Value::as_str)
                .is_some_and(|zone| place.lies(sel, zone))
            || item.get("OwnedBy").is_some()
                && super::clx_steps::known_owner(place, name).as_ref() == item.get("OwnedBy")
    });
    (plain && sel.len() > 1).then_some(is)
}

impl Script<'_> {
    /// A `CastFromZone`: its player may cast one card, for its cost or for none.
    pub(super) fn cast_now(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = [
            "who",
            "what",
            "free",
            "play",
            "spell",
            "as",
            "otherwise",
            "spend_as",
        ];
        if Self::fields(body, &known).is_none() {
            return Vec::new();
        }
        let caster = who(body, "who");
        let play = body.get("play") == Some(&json!(true));
        let mut found = Vec::new();
        for on in self.may(&caster, place) {
            if on.have {
                continue;
            }
            if let Some(on) = self.lit(&on, if play { "play" } else { "cast" }) {
                for (on, name) in self.cast_what(body, play, &on) {
                    let on = if body.get("free") == Some(&json!(true)) {
                        self.lit(&on, "without paying its mana cost")
                    } else {
                        Some(on)
                    };
                    let Some(on) = on else { continue };
                    if let Some(spell) = Self::unsaid_spell(body, &name) {
                        found.extend(
                            self.if_spell(spell, &name, &on)
                                .into_iter()
                                .map(|on| Self::is_cast(body, &name, on)),
                        );
                        continue;
                    }
                    let ends = if body.get("spend_as").is_some() {
                        self.mana_spent(body, &caster, false, &on)
                    } else {
                        vec![on]
                    };
                    for on in ends {
                        found.push(Self::is_cast(body, &name, on));
                    }
                }
            }
        }
        self.cast_declined(body, &caster, found)
    }

    /// What is done when the card is not cast, after the places where it is.
    pub(super) fn cast_declined(
        &self,
        body: &Value,
        caster: &Value,
        found: Vec<Place>,
    ) -> Vec<Place> {
        let otherwise = list(body, "otherwise");
        if otherwise.is_empty() {
            return found;
        }
        let mut all = Vec::new();
        for on in found {
            for words in [
                ". if you don't ,",
                ". otherwise ,",
                ". if you don't cast it this way ,",
                ". if you don't cast that card this way ,",
                ". if you don't cast a spell this way ,",
            ] {
                if *caster == you()
                    && let Some(mut on) = self.lit(&on, words)
                {
                    on.doer = None;
                    all.extend(self.inside(otherwise, &on));
                }
            }
        }
        all
    }

    /// "Copy it": the copy is a card of its own, "the copy".
    pub(super) fn copy_card(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["who", "what", "as"]).is_none() {
            return Vec::new();
        }
        let copier = who(body, "who");
        let name = json!({ "Bound": body["as"] });
        let mut found = Vec::new();
        for on in self.doing(&copier, "copy", place) {
            for (on, many) in self.object(&body["what"], &on) {
                if many {
                    continue;
                }
                let mut on = on.owned(&name, Some(&copier)).saying(Said {
                    nouns: vec!["copy".to_owned()],
                    ..card(&name)
                });
                on.did.push("done".to_owned());
                found.push(on);
            }
        }
        found
    }

    /// The card cast, with its name: one named before, one of several, a choice not said yet, or one of a zone.
    fn cast_what(&self, body: &Value, play: bool, place: &Place) -> Vec<(Place, Value)> {
        let what = &body["what"];
        let mut spells = list(body, "spell").to_vec();
        let mut found: Vec<(Place, Value)> = Vec::new();
        let among = place.still(what).or_else(|| shown(what, place));
        let name = plain(among.unwrap_or(what)).clone();
        let one = |found: Vec<(Place, bool)>, name: &Value| -> Vec<(Place, Value)> {
            found
                .into_iter()
                .filter(|(_, many)| !many)
                .map(|(on, _)| (on, name.clone()))
                .collect()
        };
        let new = json!({ "Unnamed": "Cast" });
        if let Some(index) = place.find(&name, false) {
            if !place.said[index].many {
                return one(self.object(&name, place), &name);
            }
            // One of several: "a spell from among them", "one of those cards".
            let mut heads = Vec::new();
            if !play {
                spells.push(json!("Spell"));
                heads.extend(
                    self.one_of(&spells, false, place)
                        .into_iter()
                        .filter_map(|(on, _)| self.lit(&on, "from among")),
                );
            }
            if list(body, "spell").is_empty() {
                heads.extend(self.lit(place, "one of"));
            }
            for on in heads {
                found.extend(
                    self.object(&name, &on)
                        .into_iter()
                        .map(|(on, _)| (on, new.clone())),
                );
            }
            return found
                .into_iter()
                .map(|(mut on, new)| {
                    let taken = new.get("Bound").and_then(Value::as_str);
                    on.leave(&name, taken.unwrap_or_default());
                    (on.saying(card(&new)), new)
                })
                .collect();
        }
        if !play {
            found.extend(self.cast_owed(&name, &spells, place));
        }
        if name.get("Bound").is_some() || name.get("Target").is_some() || name == "This" {
            if !found.is_empty() {
                return found;
            }
            return one(self.object(&name, place), &name);
        }
        // "A spell with mana value 3 or less from your hand".
        let Some(sel) = name.get("Each").and_then(Value::as_array) else {
            return found;
        };
        let mut rest = sel.clone();
        rest.retain(|item| *item != json!({ "Not": { "Type": "Land" } }));
        let zones = rest
            .iter()
            .filter(|item| item.get("In").is_some() || item.get("OwnedBy").is_some())
            .count();
        // Limits on the card are said of a "card", those on the spell of a "spell".
        let exiled = json!({ "ExiledWith": "This" });
        if !play
            && rest.len() == 2
            && rest.contains(&exiled)
            && rest.contains(&json!({ "In": "Exile" }))
        {
            let mut spell = spells;
            spell.push(json!("Spell"));
            for (on, _) in self.one_of(&spell, false, place) {
                for cards in ["cards", "the cards"] {
                    let words = format!("from among {cards} exiled with ~");
                    found.extend(self.lit(&on, &words).map(|on| (on, new.clone())));
                }
            }
        } else if rest.len() == zones && !play {
            let mut spell = spells.clone();
            spell.push(json!("Spell"));
            spell.extend(rest);
            found.extend(
                self.one_of(&spell, false, place)
                    .into_iter()
                    .map(|(on, _)| (on, new.clone())),
            );
        } else if spells.is_empty() {
            found.extend(
                self.one_of(sel, false, place)
                    .into_iter()
                    .map(|(on, _)| (on, new.clone())),
            );
        }
        let owner = owner_in(sel);
        found
            .into_iter()
            .map(|(on, name)| (on.owned(&name, owner).saying(card(&name)), name))
            .collect()
    }

    /// What the spell has to be, when the words of the one card cast do not say it.
    fn unsaid_spell<'v>(body: &'v Value, name: &Value) -> Option<&'v [Value]> {
        let spell = list(body, "spell");
        (!spell.is_empty() && name.get("Unnamed").is_none()).then_some(spell)
    }

    /// "If it's an instant spell with mana value 2 or less", "if its mana value is 3 or less" of the card cast.
    fn if_spell(&self, spell: &[Value], name: &Value, place: &Place) -> Vec<Place> {
        let Some(on) = self.lit(place, "if") else {
            return Vec::new();
        };
        let mut all = spell.to_vec();
        all.push(json!("Spell"));
        let mut found = Vec::new();
        if let Some(on) = self.lit(&on, "it's")
            && Self::only(name, place).is_some()
        {
            found.extend(self.one_of(&all, false, &on).into_iter().map(|(on, _)| on));
        }
        if let [one] = spell
            && let Some(compare) = one.get("Compare")
            && compare["stat"] == "ManaValue"
        {
            let mut starts = self.owner(name, &on);
            starts.extend(self.lit(&on, "the spell 's"));
            starts.extend(self.lit(&on, "that spell 's"));
            for on in starts {
                if let Some(on) = self.lit(&on, "mana value is") {
                    found.extend(self.compares(compare, &on));
                }
            }
        }
        found
    }

    /// The place with the card a spell now, named by the cast.
    pub(super) fn is_cast(body: &Value, name: &Value, mut place: Place) -> Place {
        let bound = body.get("as").map(|name| json!({ "Bound": name }));
        if let Some(index) = place.find(name, false) {
            let said = &mut place.said[index];
            said.nouns.push("spell".to_owned());
            said.nouns.push("cast spell".to_owned());
            said.now.extend(bound.clone());
        }
        if let Some(bound) = bound {
            let owner = place
                .owners
                .iter()
                .find(|(known, _)| known == name)
                .map(|(_, owner)| owner.clone());
            place = place.owned(&bound, owner.as_ref());
            place.did.extend(body["as"].as_str().map(str::to_owned));
        }
        place.did.push("done".to_owned());
        place.did.push("may".to_owned());
        place.closed = true;
        place.doer = None;
        place
    }

    /// "If that spell would be put into a graveyard, exile it instead".
    pub(super) fn exiled_instead(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let when = &body["when"]["ZoneChange"];
        let bounded = Self::fields(body, &["when", "by", "duration"]).is_some()
            && Self::fields(&body["when"], &["ZoneChange"]).is_some()
            && Self::fields(when, &["what", "from", "to"]).is_some()
            && body["by"] == json!({ "MoveTo": "Exile" })
            && (body["duration"] == "UntilEndOfTurn" || body["duration"] == "Forever")
            && when["from"] == "Stack"
            && when["to"] == "Graveyard";
        if !bounded {
            return found;
        }
        let mut what = list(when, "what").to_vec();
        what.retain(|item| *item != json!({ "In": "Stack" }) && item != "Spell");
        let ([one], Some(on)) = (what.as_slice(), self.lit(place, "if")) else {
            return found;
        };
        let Some(name) = one.get("Is").map(plain) else {
            return found;
        };
        let Some(index) = place.find(name, false) else {
            return found;
        };
        let said = &place.said[index];
        let mut heads: Vec<Place> = if said.many {
            Vec::new()
        } else {
            self.object(name, &on)
                .into_iter()
                .map(|(on, _)| on)
                .collect()
        };
        if place.alone(index, "cast") {
            heads.extend(self.lit(&on, "a spell cast this way"));
        }
        // A card said to be cast a sentence before is a spell when it goes to the graveyard from the stack.
        let may_cast = place
            .lets
            .iter()
            .any(|(known, what)| known == super::clz_exiles::MAY_CAST && what == name);
        let spells = |said: &Said| said.nouns.iter().any(|noun| noun == "spell");
        if may_cast && !said.many && !place.said.iter().any(spells) {
            for words in ["that spell", "a spell cast this way"] {
                heads.extend(self.lit(&on, words));
            }
        }
        let owner = place
            .owners
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, owner)| owner.clone());
        for on in heads {
            let Some(on) = self.lit(&on, "would be put into") else {
                continue;
            };
            let mut ends: Vec<Place> = self.lit(&on, "a graveyard").into_iter().collect();
            if let Some(owner) = &owner {
                ends.extend(
                    self.owner(owner, &on)
                        .iter()
                        .filter_map(|on| self.lit(on, "graveyard")),
                );
            }
            for on in self.owner(name, &on) {
                ends.extend(self.lit(&on, "owner 's graveyard"));
            }
            for on in ends {
                let on = self.lit(&on, "this turn").unwrap_or(on);
                if let Some(on) = self.lit(&on, ", exile it instead") {
                    found.push(Place {
                        said: place.said.clone(),
                        closed: true,
                        doer: None,
                        ..on
                    });
                }
            }
        }
        found
    }
}

/// A card chosen by casting it.
fn card(name: &Value) -> Said {
    Said {
        now: vec![name.clone()],
        was: Vec::new(),
        nouns: vec!["card".to_owned()],
        many: false,
        player: false,
    }
}
