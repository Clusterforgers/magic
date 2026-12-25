//! czb: cards exiled face down, and who may look at them: "exile the top card of your library face down. You may look at
//! that card for as long as it remains exiled".

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{entry, mentions, who};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// What a face-down exile takes from a library.
struct Hidden {
    /// Whose library.
    owner: Value,
    /// How many cards.
    count: Value,
    /// The name of the cards in exile.
    name: Option<Value>,
    /// Whether the player who exiled them may look at them as long as they remain exiled.
    held: bool,
    /// How many steps of the data this is.
    steps: usize,
}

impl Hidden {
    /// The first steps read as a face-down exile from the top of a library.
    fn of(effects: &[Value]) -> Option<Hidden> {
        let bound = |body: &Value| body.get("as").map(|name| json!({ "Bound": name }));
        let (kind, first) = entry(effects.first()?)?;
        let yes = json!(true);
        match kind {
            "LookAtTop" => {
                let body = effects.get(1)?.get("ExileHidden")?;
                Script::fields(first, &["who", "count", "as"])?;
                Script::fields(body, &["what", "held", "as"])?;
                let fits = body["what"] == json!({ "Bound": first["as"] })
                    && body.get("held") == Some(&yes)
                    && !effects[2..]
                        .iter()
                        .any(|step| mentions(step, &body["what"]));
                fits.then(|| Hidden {
                    owner: who(first, "who"),
                    count: first.get("count").cloned().unwrap_or(json!(1)),
                    name: bound(body),
                    held: true,
                    steps: 2,
                })
            }
            "ExileHidden" => {
                Script::fields(first, &["what", "sealed", "as"])?;
                let sel = first["what"].get("Each")?.as_array()?;
                let own = [
                    json!({ "In": "Library" }),
                    json!({ "OwnedBy": "You" }),
                    json!("TopOfLibrary"),
                ];
                let fits = sel.len() == 3
                    && own.iter().all(|item| sel.contains(item))
                    && first.get("sealed") == Some(&yes);
                fits.then(|| Hidden {
                    owner: you(),
                    count: json!(1),
                    name: bound(first),
                    held: false,
                    steps: 1,
                })
            }
            "ExileTop" => {
                Script::fields(first, &["who", "count", "as", "r406_held_by"])?;
                (*first.get("r406_held_by")? == you()).then(|| Hidden {
                    owner: who(first, "who"),
                    count: first.get("count").cloned().unwrap_or(json!(1)),
                    name: bound(first),
                    held: true,
                    steps: 1,
                })
            }
            _ => None,
        }
    }
}

impl Script<'_> {
    /// Cards exiled face down from the top of a library, with who may look at them.
    pub(super) fn exiled_face_down(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let Some(hidden) = Hidden::of(effects) else {
            return Vec::new();
        };
        let mut steps = hidden.steps;
        let mut held = hidden.held;
        // A rule of its own may let the player look.
        if !held
            && let Some(only) = effects.get(steps).and_then(Self::looks_at)
            && Some(only) == hidden.name.as_ref()
        {
            held = true;
            steps += 1;
        }
        let many = hidden.count != json!(1);
        let mut heads = Vec::new();
        for on in self.doing(&you(), "exile", place) {
            if many {
                if let Some(on) = self.lit(&on, "the top") {
                    for on in self.number(&hidden.count, &on) {
                        heads.extend(self.lit(&on, "cards of"));
                    }
                }
            } else {
                heads.extend(self.lit(&on, "the top card of"));
            }
        }
        let name = hidden
            .name
            .clone()
            .unwrap_or(json!({ "Unnamed": "Hidden" }));
        let mut found = Vec::new();
        for on in heads {
            for on in self.owner(&hidden.owner, &on) {
                let Some(on) = self.lit(&on, "library face down") else {
                    continue;
                };
                let mut on = on.owned(&name, Some(&hidden.owner)).saying(Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns: vec!["card".to_owned(), "exiled card".to_owned()],
                    many,
                    player: false,
                });
                on.zones.push((name.clone(), "Exile".to_owned()));
                on.did.push("done".to_owned());
                if !held {
                    found.push((steps, on));
                    continue;
                }
                let Some(look) = self.lit(&on, ". you may look at") else {
                    continue;
                };
                for (mut on, _) in self.object(&name, &look) {
                    let words = if many {
                        "for as long as they remain exiled"
                    } else {
                        "for as long as it remains exiled"
                    };
                    on.doer = None;
                    if let Some(mut on) = self.lit(&on, words) {
                        on.closed = true;
                        found.push((steps, on));
                    }
                }
            }
        }
        found
    }

    /// "You may look at and play that card for as long as it remains exiled": two permissions of one time in one sentence.
    pub(super) fn looks_and_plays(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        // The cards exiled so that their player may look at them, then the permission to play them.
        let Some(hidden) = Hidden::of(effects).filter(|hidden| hidden.held) else {
            return Vec::new();
        };
        let Some(next) = effects.get(hidden.steps) else {
            return Vec::new();
        };
        let forever = next["Rule"]["duration"] == "Forever"
            && next["Rule"]["rule"]["MayCast"].get("only") == hidden.name.as_ref()
            && hidden.name.is_some();
        let both = ["look", "at", "and"];
        let Some(at) = (place.at..self.words.len().saturating_sub(3))
            .find(|&at| self.words[at..at + 3] == both)
            .filter(|_| forever)
        else {
            return Vec::new();
        };
        let mut words = self.words.to_vec();
        words.drain(at..at + 3);
        let script = self.with_words(&words);
        // Told face down without the look, whose time is that of the permission.
        let plain = json!({ "ExileTop": {
            "who": hidden.owner, "count": hidden.count, "as": hidden.name.as_ref().map(|name| name["Bound"].clone()),
        } });
        let mut found = Vec::new();
        for on in script.steps(&[plain], place) {
            let Some(on) = script.lit(&on, "face down .") else {
                continue;
            };
            let on = Place {
                fresh: true,
                doer: None,
                ..on
            };
            for mut on in script.steps(std::slice::from_ref(next), &on) {
                if on.at > at {
                    on.at += 3;
                    on.closed = true;
                    found.push((hidden.steps + 1, on));
                }
            }
        }
        found
    }
}
