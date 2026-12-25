//! cly: what the owner of a thing does with it ("the owner of target creature shuffles it into their library", "its owner
//! puts it on their choice of the top or bottom of their library").

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{entry, list, who};
use super::clx_text::Place;
use super::clx_toward::Script;

/// Two places of a library a player picks from: who picks, what is moved, whether the higher is the top, how many steps.
struct Ends<'v> {
    /// Who picks.
    who: Value,
    /// What is moved.
    what: &'v Value,
    /// Whether the higher place is the top and not the second from it.
    top: bool,
    /// The steps read.
    count: usize,
}

/// The object a list of one move puts at this place of its owner's library.
fn put_at<'v>(steps: &'v [Value], place: &Value) -> Option<&'v Value> {
    let [step] = steps else { return None };
    let ("Move", body) = entry(step)? else {
        return None;
    };
    Script::fields(body, &["what", "to"])?;
    (body["to"] == json!({ "Library": { "place": place } })).then_some(&body["what"])
}

/// The choice of two places that these steps are, a `OneOf` or a word chosen and asked about.
fn ends(steps: &[Value]) -> Option<Ends<'_>> {
    let (kind, body) = entry(steps.first()?)?;
    let bottom = json!("Bottom");
    if kind == "OneOf" {
        Script::fields(body, &["who", "options"])?;
        let [high, low] = list(body, "options") else {
            return None;
        };
        let (high, low) = (high.as_array()?, low.as_array()?);
        let what = put_at(high, &json!("Top"))?;
        return (put_at(low, &bottom) == Some(what)).then(|| Ends {
            who: who(body, "who"),
            what,
            top: true,
            count: 1,
        });
    }
    if kind != "ChooseValue" {
        return None;
    }
    let fields = Script::fields(body, &["who", "kind", "as"])?;
    let top = if fields["kind"] == json!({ "Options": ["Top", "Bottom"] }) {
        true
    } else if fields["kind"] == json!({ "Options": ["Second from the top", "Bottom"] }) {
        false
    } else {
        return None;
    };
    let ("If", asked) = entry(steps.get(1)?)? else {
        return None;
    };
    Script::fields(asked, &["condition", "then", "otherwise"])?;
    let named = json!({ "ChosenWord": { "name": fields["as"], "word": "Bottom" } });
    let high = if top {
        json!("Top")
    } else {
        json!({ "Below": 1 })
    };
    let what = put_at(list(asked, "then"), &bottom)?;
    let same = put_at(list(asked, "otherwise"), &high) == Some(what);
    (asked["condition"] == named && same).then(|| Ends {
        who: who(body, "who"),
        what,
        top,
        count: 2,
    })
}

/// A quality as the several it asks for at once: `Not` of any `Not`.
fn at_once(item: &Value) -> Vec<Value> {
    let parts = item.get("Not").map_or(&[][..], |not| list(not, "AnyOf"));
    let all: Option<Vec<Value>> = parts.iter().map(|part| part.get("Not").cloned()).collect();
    all.filter(|all| !all.is_empty())
        .unwrap_or_else(|| vec![item.clone()])
}

/// Whether a quality is a card type or not being of one.
fn is_kind(item: &Value) -> bool {
    item.get("Type").is_some() || item.get("Not").is_some_and(|not| not.get("Type").is_some())
}

/// The permanent of a target that is a spell or a permanent, when what is asked of the spell is asked of both.
pub(super) fn spell_or(what: &Value) -> Option<Vec<Value>> {
    let ways: Vec<Vec<Value>> = if let [one, two] = list(what, "Either") {
        vec![list(one, "Object").to_vec(), list(two, "Object").to_vec()]
    } else if let [one] = list(what, "Object") {
        list(one, "AnyOf").iter().map(at_once).collect()
    } else {
        return None;
    };
    let lies = json!({ "In": "Battlefield" });
    let [one, two] = <[Vec<Value>; 2]>::try_from(ways).ok()?;
    let (mut spell, mut permanent) = if one.contains(&json!("Spell")) {
        (one, two)
    } else {
        (two, one)
    };
    let named = permanent.contains(&lies) || what.get("Either").is_some();
    if !spell.contains(&json!("Spell")) || !named || permanent.contains(&json!("Spell")) {
        return None;
    }
    spell.retain(|item| item != "Spell" && *item != json!({ "In": "Stack" }));
    permanent.retain(|item| *item != lies);
    let plain = spell.iter().all(|item| permanent.contains(item))
        && permanent
            .iter()
            .all(|item| spell.contains(item) != is_kind(item));
    plain.then_some(permanent)
}

impl Script<'_> {
    /// The places after "the owner of target creature", "its owner", "target creature's owner".
    fn owner_of(&self, what: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(on) = self.lit(place, "the owner of") {
            found.extend(self.object(what, &on));
        }
        for on in self.owner(what, place) {
            found.extend(self.lit(&on, "owner").map(|on| (on, false)));
        }
        found.retain(|(_, many)| !many);
        found.into_iter().map(|(on, _)| on).collect()
    }

    /// The places after a thing put at one of two places of its owner's library, with the steps read, or shuffled there by
    /// its owner.
    pub(super) fn owner_puts(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        if let Some(Ends {
            who,
            what,
            top,
            count,
        }) = ends(effects)
        {
            let told = |on: Place| {
                let step = json!({ "Move": { "what": what, "to": { "Library": {} } } });
                (count, Self::told(std::slice::from_ref(&step), on))
            };
            if who == json!({ "OwnerOf": what }) {
                let words = if top {
                    "on their choice of the top or bottom of their library"
                } else {
                    "into their library second from the top or on the bottom"
                };
                for on in self.owner_of(what, place) {
                    let Some(on) = self.lit(&on, "puts") else {
                        continue;
                    };
                    for (on, _) in self.object(what, &on) {
                        found.extend(self.lit(&on, words).map(told));
                    }
                }
            } else if who == you() && top {
                for on in self.doing(&you(), "put", place) {
                    for (on, many) in self.object(what, &on) {
                        if many {
                            continue;
                        }
                        let Some(on) = self.lit(&on, "on your choice of the top or bottom of")
                        else {
                            continue;
                        };
                        for on in self.owner(what, &on) {
                            found.extend(self.lit(&on, "owner 's library").map(told));
                        }
                    }
                }
            }
        }
        if let Some(("Move", body)) = effects.first().and_then(entry)
            && put_at(&effects[..1], &json!("Shuffled")).is_some()
        {
            for on in self.owner_of(&body["what"], place) {
                let Some(on) = self.lit(&on, "shuffles") else {
                    continue;
                };
                for (on, _) in self.object(&body["what"], &on) {
                    let on = self.lit(&on, "into their library");
                    found.extend(on.map(|on| (1, Self::told(&effects[..1], on))));
                }
            }
        }
        found
    }
}
