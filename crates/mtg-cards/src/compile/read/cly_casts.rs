//! cly: a step that lets a player play or cast cards for a time, in the words of a clause: who may, which cards of those
//! named before, for how long, for free, and with what mana ("until the end of your next turn, you may cast spells from
//! among those cards, and mana of any type can be spent to cast them").

use serde_json::{Value, json};

use super::clx_names::{plain, you};
use super::clx_steps::who;
use super::clx_text::Place;
use super::clx_toward::Script;

/// What is still to be said of a permission after its cards.
#[derive(Clone, Copy, PartialEq)]
struct Left {
    /// For how long.
    time: bool,
    /// That it is free.
    free: bool,
}

/// The cards of a permission as the words name them.
struct Cards<'v> {
    /// The object or objects.
    name: &'v Value,
    /// What is asked of them besides, but for what "cast" says by itself.
    kinds: Vec<Value>,
    /// Whether lands may be played too.
    play: bool,
    /// Whether only one may be played in all.
    one: bool,
}

/// The words of a duration, those that may only open the sentence apart.
fn time_words(duration: &Value) -> &'static [&'static str] {
    match duration.as_str() {
        Some("UntilEndOfTurn") => &["this turn", "until end of turn"],
        Some("UntilEndOfYourNextTurn") => &[
            "until the end of your next turn",
            "until end of your next turn",
        ],
        Some("UntilYourNextTurn") => &["until your next turn"],
        // Only that turn, not the time before it.
        Some("TheirNextTurn") => &["during your next turn"],
        Some("UntilYourNextEndStep") => &["until your next end step"],
        Some("WhileYouControlSource") => &["for as long as you control ~"],
        Some("WhileSourceOnBattlefield") => &["for as long as ~ remains on the battlefield"],
        _ => &[],
    }
}

impl Script<'_> {
    /// A `Rule` step that is a permission to play or cast cards named before.
    pub(super) fn cast_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = [
            "who", "what", "from", "only", "play", "free", "limit", "spend_as", "when",
        ];
        let permission = &body["rule"]["MayCast"];
        let duration = &body["duration"];
        if Self::fields(body, &["rule", "duration"]).is_none()
            || Self::fields(&body["rule"], &["MayCast"]).is_none()
            || Self::fields(permission, &known).is_none()
        {
            return Vec::new();
        }
        let caster = who(permission, "who");
        // "Your next turn" is the turn of who controls the ability.
        if caster != you() && !matches!(duration.as_str(), Some("UntilEndOfTurn" | "Forever")) {
            return Vec::new();
        }
        let Some(cards) = Self::cards_of(permission, place) else {
            return Vec::new();
        };
        let left = Left {
            time: true,
            free: permission.get("free") == Some(&json!(true)),
        };
        let mut starts = vec![(place.clone(), left)];
        if permission.get("when").is_some() {
            // The condition says when, in place of a time.
            let Some(on) = self.cle3_while_counted(body, place) else {
                return Vec::new();
            };
            starts = vec![(
                on,
                Left {
                    time: false,
                    ..left
                },
            )];
        }
        for on in self.for_time(duration, cards.name, place) {
            if permission.get("when").is_none()
                && let Some(on) = self.lit(&on, ",")
            {
                starts.push((
                    on,
                    Left {
                        time: false,
                        ..left
                    },
                ));
            }
        }
        let mut found = Vec::new();
        for (start, left) in starts {
            for on in self.may(&caster, &start) {
                if on.have {
                    continue;
                }
                for (on, many) in self.played(&cards, &on) {
                    let mut ends = Vec::new();
                    self.permitted(duration, &cards, many, left, &on, &mut ends);
                    for on in ends {
                        found.extend(self.mana_spent(permission, &caster, many, &on));
                    }
                }
            }
        }
        for on in &mut found {
            on.doer = None;
            on.closed = true;
            on.have = false;
        }
        Self::few(&mut found);
        found
    }

    /// The cards of a permission, when they are named by one name and lie in the zone it opens.
    fn cards_of<'v>(permission: &'v Value, place: &Place) -> Option<Cards<'v>> {
        let play = permission.get("play") == Some(&json!(true));
        let mut kinds: Vec<Value> = permission
            .get("what")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        // Only a land is played and not cast.
        kinds.retain(|kind| play || *kind != json!({ "Not": { "Type": "Land" } }));
        let name = if let Some(only) = permission.get("only") {
            place.still(only).unwrap_or(only)
        } else {
            let at = kinds.iter().position(|kind| kind.get("Is").is_some())?;
            kinds.remove(at);
            permission["what"]
                .as_array()?
                .iter()
                .find_map(|kind| kind.get("Is"))?
        };
        let name = plain(name);
        let zone = permission.get("from")?.as_str()?;
        let lies = place.lies(&[json!({ "Is": name })], zone);
        if !lies || kinds.iter().any(|kind| kind.get("Is").is_some()) {
            return None;
        }
        let one = match permission.get("limit") {
            None => false,
            Some(limit) if *limit == json!(1) => true,
            Some(_) => return None,
        };
        Some(Cards {
            name,
            kinds,
            play,
            one,
        })
    }

    /// "Play it", "cast red spells from among them", "play one of those cards", with whether the words are for several.
    fn played(&self, cards: &Cards<'_>, place: &Place) -> Vec<(Place, bool)> {
        let mut found = Vec::new();
        let Some(index) = place.find(cards.name, false) else {
            return found;
        };
        let several = place.said[index].many;
        let verb = if cards.play { "play" } else { "cast" };
        if let Some(on) = self.lit(place, verb)
            && cards.kinds.is_empty()
        {
            if cards.one && several {
                if let Some(on) = &self.lit(&on, "one of") {
                    found.extend(
                        self.object(cards.name, on)
                            .into_iter()
                            .map(|(on, _)| (on, false)),
                    );
                }
            } else {
                found.extend(self.object(cards.name, &on));
                // "You may play cards exiled this way".
                let sel = [json!({ "Is": cards.name }), json!({ "In": "Exile" })];
                if several && place.lies(&sel[..1], "Exile") {
                    found.extend(
                        self.group(&sel, true, &on)
                            .into_iter()
                            .map(|(on, _)| (on, true)),
                    );
                }
            }
        }
        if !several {
            return found;
        }
        let mut heads: Vec<(Place, bool)> = Vec::new();
        if cards.play {
            if cards.kinds.is_empty() && !cards.one {
                heads.extend(
                    self.lit(place, "play lands and cast spells")
                        .map(|on| (on, true)),
                );
            }
        } else if let Some(on) = self.lit(place, "cast") {
            let mut spells = cards.kinds.clone();
            spells.push(json!("Spell"));
            if cards.one {
                heads.extend(
                    self.one_of(&spells, false, &on)
                        .into_iter()
                        .map(|(on, _)| (on, false)),
                );
                if let Some(on) = self.lit(&on, "one") {
                    heads.extend(
                        self.group(&spells, false, &on)
                            .into_iter()
                            .map(|(on, _)| (on, false)),
                    );
                }
            } else {
                heads.extend(
                    self.group(&spells, true, &on)
                        .into_iter()
                        .map(|(on, _)| (on, true)),
                );
                if let Some(on) = self.lit(&on, "any number of") {
                    heads.extend(
                        self.group(&spells, true, &on)
                            .into_iter()
                            .map(|(on, _)| (on, true)),
                    );
                }
            }
        }
        for (on, many) in heads {
            if let Some(on) = self.lit(&on, "from among") {
                found.extend(
                    self.object(cards.name, &on)
                        .into_iter()
                        .map(|(on, _)| (on, many)),
                );
            }
        }
        found
    }

    /// The time and the waived cost after the cards, in either order.
    fn permitted(
        &self,
        duration: &Value,
        cards: &Cards<'_>,
        many: bool,
        left: Left,
        place: &Place,
        found: &mut Vec<Place>,
    ) {
        if !left.time && !left.free {
            found.push(place.clone());
            return;
        }
        if left.free {
            let words = if many {
                "without paying their mana costs"
            } else {
                "without paying its mana cost"
            };
            if let Some(on) = self.lit(place, words) {
                let left = Left {
                    free: false,
                    ..left
                };
                self.permitted(duration, cards, many, left, &on, found);
            }
        }
        if left.time {
            for on in self.for_time(duration, cards.name, place) {
                let left = Left {
                    time: false,
                    ..left
                };
                self.permitted(duration, cards, many, left, &on, found);
            }
        }
    }

    /// The words of a duration; a permission for good is one for as long as the card remains exiled.
    fn for_time(&self, duration: &Value, name: &Value, place: &Place) -> Vec<Place> {
        let mut found: Vec<Place> = time_words(duration)
            .iter()
            .filter_map(|words| self.lit(place, words))
            .collect();
        if duration == "Forever"
            && place.lies(&[json!({ "Is": name })], "Exile")
            && let Some(on) = self.lit(place, "for as long as")
        {
            for (on, many) in self.object(name, &on) {
                let words = if many {
                    "remain exiled"
                } else {
                    "remains exiled"
                };
                found.extend(self.lit(&on, words));
            }
        }
        found
    }

    /// What mana may be spent, after the permission or as a sentence of its own; the place itself when any mana is the
    /// mana it is.
    pub(super) fn mana_spent(
        &self,
        permission: &Value,
        caster: &Value,
        many: bool,
        place: &Place,
    ) -> Vec<Place> {
        let Some(spend) = permission.get("spend_as") else {
            return vec![place.clone()];
        };
        let kind = match spend.as_str() {
            Some("AnyColor") => "color",
            Some("AnyType") => "type",
            _ => return Vec::new(),
        };
        let mut found = Vec::new();
        for joint in [", and", "and", "."] {
            let Some(on) = self.lit(place, joint) else {
                continue;
            };
            let mut heads: Vec<(Place, bool)> = vec![(on.clone(), false)];
            if joint == "." && *caster == you() {
                heads.extend(
                    self.lit(&on, "if you cast a spell this way ,")
                        .map(|on| (on, true)),
                );
            }
            for (on, spell) in heads {
                let mut starts = Vec::new();
                if kind == "type" {
                    starts.extend(self.lit(&on, "mana of any type can be spent to cast"));
                }
                for on in self.may(caster, &on) {
                    let words = format!("spend mana as though it were mana of any {kind} to cast");
                    starts.extend(self.lit(&on, &words));
                }
                let ends: &[&str] = match (spell, many) {
                    (true, _) => &["it", "that spell"],
                    (false, true) => &[
                        "them",
                        "those spells",
                        "spells this way",
                        "a spell this way",
                    ],
                    (false, false) => &["it", "that spell", "a spell this way"],
                };
                for on in starts {
                    found.extend(ends.iter().filter_map(|end| self.lit(&on, end)));
                }
            }
        }
        found
    }
}
