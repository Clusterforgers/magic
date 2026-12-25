//! clz: what the last two named do to each other ("those creatures fight each other") and one more or one less than the
//! step before did ("that many cards plus one").

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// What "any other target" leaves out: the target before it, or the one thing the data names.
pub(super) fn any_but(what: &Value) -> Option<Value> {
    if let Some(another) = what.get("Another") {
        let [one] = list(another, "earlier") else {
            return None;
        };
        return (another["what"] == "AnyTarget" && another.as_object()?.len() == 2)
            .then(|| json!({ "Target": one }));
    }
    let parts = list(what, "Either");
    let mut kinds: Vec<&str> = Vec::new();
    let mut but: Option<Value> = None;
    for part in parts.iter().filter(|part| **part != "Player") {
        let [kind, not] = list(part, "Object") else {
            return None;
        };
        let known = if not == "Other" {
            json!("This")
        } else {
            not.get("Not")?.get("Is")?.clone()
        };
        if but.as_ref().is_some_and(|but| *but != known) {
            return None;
        }
        but = Some(known);
        let one = std::slice::from_ref(kind);
        for kind in kind
            .get("AnyOf")
            .and_then(Value::as_array)
            .map_or(one, Vec::as_slice)
        {
            kinds.push(kind.get("Type")?.as_str()?);
        }
    }
    kinds.sort_unstable();
    let all = kinds == ["Battle", "Creature", "Planeswalker"];
    (all && parts.contains(&json!("Player"))).then_some(but?)
}

/// The words of a target of any kind that is none of those before it: "another target", "a third target".
pub(super) fn any_after(what: &Value, index: u64) -> Option<&'static str> {
    let another = what.get("Another")?;
    let before: Vec<Value> = (0..index).map(|at| json!(at)).collect();
    if another["what"] != "AnyTarget"
        || another["earlier"] != json!(before)
        || another.as_object()?.len() != 2
    {
        return None;
    }
    match index {
        1 => Some("another target"),
        2 => Some("a third target"),
        _ => None,
    }
}

/// The group of a third target without its being another than the first and the second.
pub(super) fn than_both(sel: &[Value], index: u64) -> Option<Vec<Value>> {
    if index != 2 {
        return None;
    }
    let not = |at: u64| json!({ "Not": { "Is": { "Target": at } } });
    let mut rest = sel.to_vec();
    for at in 0..2 {
        let place = rest.iter().position(|item| *item == not(at))?;
        rest.remove(place);
    }
    Some(rest)
}

impl Script<'_> {
    /// "Those creatures fight each other": the only two creatures named.
    pub(super) fn each_other(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["what", "with"]).is_none() {
            return found;
        }
        let names = [plain(&body["what"]), plain(&body["with"])];
        let [Some(one), Some(two)] = names.map(|name| place.find(name, false)) else {
            return found;
        };
        let things: Vec<usize> = (0..place.said.len())
            .filter(|index| !place.said[*index].player)
            // The card itself is none of them while no word names it.
            .filter(|index| {
                [one, two].contains(index)
                    || !place.said[*index].is(&json!("This"), false)
                    || self.words[..place.at].iter().any(|word| word == "~")
            })
            .collect();
        let creatures = things.iter().all(|index| {
            let said = &place.said[*index];
            !said.many && said.nouns.iter().any(|noun| noun == "creature")
        });
        if one == two || things.len() != 2 || !creatures {
            return found;
        }
        for words in ["those creatures fight each other", "they fight each other"] {
            found.extend(self.lit(place, words));
        }
        found
    }

    /// "Each of those creatures with flying": of several named before, those with a quality more.
    pub(super) fn each_of_those(&self, sel: &[Value], place: &Place) -> Vec<(Place, Vec<String>)> {
        let mut rest = sel.to_vec();
        let Some(at) = rest.iter().position(|item| item.get("Is").is_some()) else {
            return Vec::new();
        };
        let name = rest.remove(at);
        let name = plain(&name["Is"]);
        let Some(index) = place.find(name, false) else {
            return Vec::new();
        };
        if rest.is_empty() || !place.said[index].many {
            return Vec::new();
        }
        let Some(on) = self.lit(place, "each of") else {
            return Vec::new();
        };
        let nouns = place.said[index].nouns.clone();
        self.object(name, &on)
            .iter()
            .flat_map(|(on, _)| self.clauses(&rest, true, on))
            .map(|on| (on, nouns.clone()))
            .collect()
    }

    /// "Those creatures", "each of those creatures": a whole group the step before was said of, the last named by its
    /// noun; `head` is what stands before "those".
    pub(super) fn those_again(&self, sel: &[Value], head: &str, place: &Place) -> Vec<Place> {
        let all = json!({ "Each": sel });
        let Some(index) = place.find(&all, false).filter(|_| !sel.is_empty()) else {
            return Vec::new();
        };
        let said = &place.said[index];
        if !said.many || said.player {
            return Vec::new();
        }
        let later = |noun: &String| {
            let after = &place.said[index + 1..];
            after
                .iter()
                .any(|said| said.many && said.nouns.contains(noun))
        };
        said.nouns
            .iter()
            .filter(|noun| !noun.contains(' ') && !later(noun))
            .filter_map(|noun| {
                self.lit(
                    place,
                    &format!("{head}those {}", super::clx_names::many(noun)),
                )
            })
            .collect()
    }

    /// Whether an amount is how many the step just before took.
    pub(super) fn just_done(amount: &Value, place: &Place) -> bool {
        let all = amount.get("CountOf").and_then(|count| {
            let none = list(count, "filter").is_empty();
            (none && Self::fields(count, &["of", "filter"]).is_some())
                .then(|| count["of"].get("Bound")?.as_str())
                .flatten()
        });
        amount
            .get("Bound")
            .and_then(Value::as_str)
            .and_then(|name| name.strip_suffix("~moved"))
            .or_else(|| super::clx_amounts::moved(amount))
            .or(all)
            .is_some_and(|name| place.did.iter().any(|did| did == name))
    }

    /// "That many cards plus one", "that many cards minus one".
    pub(super) fn and_one(&self, amount: &Value, place: &Place) -> Option<Place> {
        let [many, more] = list(amount, "Sum") else {
            return None;
        };
        if !Self::just_done(many, place) {
            return None;
        }
        let words = match more.as_i64()? {
            1 => "that many cards plus one",
            -1 => "that many cards minus one",
            _ => return None,
        };
        self.lit(place, words)
    }
}
