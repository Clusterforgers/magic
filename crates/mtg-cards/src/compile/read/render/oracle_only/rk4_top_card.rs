//! rk4: the one top card of your library looked at, revealed or exiled, and what happens if it is of a kind (checker
//! only): "Look at the top card of your library. If it's a land card, you may put it onto the battlefield tapped. If you
//! don't put the card onto the battlefield, put it into your hand.", "Reveal the top card of your library. If it's a
//! creature card, put it into your hand. Otherwise, put it into your graveyard." The kind is worded as a search for such
//! a card words it, and steps that do something else are written alone.

use serde_json::{Value, json};

use super::rk4_look_pick::{alone, bound, keys, searched};
use super::twin_json::lowered;
use crate::ability::Ability;

/// The place a card is put, as the print says it.
fn place(to: &Value) -> Option<&'static str> {
    let places = [
        (json!("Hand"), "into your hand"),
        (json!("Graveyard"), "into your graveyard"),
        (json!({ "Battlefield": {} }), "onto the battlefield"),
        (
            json!({ "Battlefield": { "tapped": true } }),
            "onto the battlefield tapped",
        ),
        (
            json!({ "Library": { "place": "Bottom" } }),
            "on the bottom of your library",
        ),
    ];
    places
        .into_iter()
        .find(|(place, _)| place == to)
        .map(|(_, words)| words)
}

/// The names the look binds, and what is left of the library's top.
struct Card<'a> {
    /// The ability.
    ability: &'a Ability,
    /// The name of the card.
    top: &'a str,
}

impl Card<'_> {
    /// Whether the value is the card: by its name, or as the top card of your library when `still` there.
    fn is(&self, value: &Value, still: bool) -> bool {
        let it = json!({ "Is": { "Bound": self.top } });
        bound(value) == Some(self.top)
            || (still
                && [
                    json!({ "Each": [{ "In": "Library" }, { "OwnedBy": "You" }, "TopOfLibrary"] }),
                    json!({ "Each": [{ "In": "Library" }, it] }),
                    json!({ "Each": [it, { "In": "Library" }] }),
                ]
                .contains(value))
    }

    /// Where a step that does nothing else puts the card.
    fn put(&self, step: &Value, still: bool) -> Option<&'static str> {
        let step = step.get("Move")?;
        (keys(step) == 2 && self.is(step.get("what")?, still)).then_some(())?;
        place(step.get("to")?)
    }

    /// Whether the step leaves the card where it is, on top.
    fn stays(&self, step: &Value) -> bool {
        let to = &step["Move"]["to"]["Library"];
        keys(&step["Move"]) == 2
            && bound(&step["Move"]["what"]) == Some(self.top)
            && to["place"] == json!("Top")
            && keys(to) == 1 + usize::from(to.get("order").is_some())
    }

    /// What the card is asked to be, and whether it is asked to be that or not.
    fn asked<'v>(&self, condition: &'v Value) -> Option<(&'v [Value], bool)> {
        if let Some(matches) = condition.get("Matches") {
            (keys(matches) == 2 && self.is(matches.get("subject")?, false)).then_some(())?;
            return Some((matches.get("selector")?.as_array()?, true));
        }
        let count = condition.get("CountOf")?;
        self.is(count.get("subject")?, false).then_some(())?;
        let holds = match (count.get("op")?.as_str()?, count.get("right")?.as_u64()?) {
            ("Ge" | "Eq", 1) | ("Gt", 0) => true,
            ("Eq", 0) => false,
            _ => return None,
        };
        Some((count.get("selector")?.as_array()?, holds))
    }

    /// What the steps of a branch do, without a capital or a period, and the place the card may be put.
    fn branch(&self, steps: &[Value]) -> Option<(Vec<String>, Option<&'static str>)> {
        if let [step] = steps {
            if let Some(to) = self.put(step, true) {
                let texts = ["it", "that card", "the card"].map(|it| format!("put {it} {to}"));
                return Some((texts.to_vec(), None));
            }
            if let Some([inner]) = step
                .pointer("/May/effects")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                && keys(&step["May"]) == 1
                && let Some(to) = self.put(inner, true)
            {
                let texts = ["it", "that card"].map(|it| format!("you may put {it} {to}"));
                return Some((texts.to_vec(), Some(to)));
            }
        }
        let texts = alone(self.ability, steps, &[self.top])?;
        let texts = texts
            .iter()
            .map(|text| lowered(text.trim_end_matches('.')))
            .collect();
        Some((texts, None))
    }
}

/// Every sentence joined to every text.
fn join(texts: &[String], sentences: &[String]) -> Vec<String> {
    texts
        .iter()
        .flat_map(|text| {
            sentences
                .iter()
                .map(move |sentence| format!("{text}. {sentence}"))
        })
        .collect()
}

/// "If it's a land card" and "If that card is a land card".
fn kinds(filter: &[Value], what: &[String]) -> Vec<String> {
    let phrases = searched(filter, &json!({ "min": 1, "max": 1 }));
    phrases
        .iter()
        .flat_map(|phrase| {
            ["it's", "that card is"].map(|is| {
                what.iter()
                    .map(|what| format!("If {is} {phrase}, {what}"))
                    .collect::<Vec<_>>()
            })
        })
        .flatten()
        .collect()
}

/// "If you don't put the card onto the battlefield, put it into your hand."
fn otherwise(first: &str, may: bool, then: &str) -> Vec<String> {
    let first = first.trim_end_matches(" tapped");
    let may = if may { "you may " } else { "" };
    [
        format!(" put the card {first}"),
        format!(" put it {first}"),
        String::new(),
    ]
    .iter()
    .map(|not| format!("If you don't{not}, {may}put it {then}"))
    .collect()
}

/// The sentences of the look at the top card and what follows, without a capital at their start or a period at their end.
pub(super) fn sentences(ability: &Ability, steps: &[Value]) -> Option<Vec<String>> {
    let (first, mut rest) = steps.split_first()?;
    let exiled = first.get("ExileTop");
    let look = first.get("LookAtTop").or(exiled)?;
    (keys(look) == 1).then_some(())?;
    let top = look.get("as")?.as_str()?;
    let card = Card { ability, top };
    let shown = exiled.is_none()
        && rest.first() == Some(&json!({ "Reveal": { "what": { "Bound": top } } }));
    if shown {
        rest = &rest[1..];
    }
    let verb = match (exiled, shown) {
        (Some(_), _) => "exile",
        (None, true) => "reveal",
        (None, false) => "look at",
    };
    let mut texts = vec![format!("{verb} the top card of your library")];
    let step = rest.first()?;
    if exiled.is_none() && step.get("Choose").is_some() {
        return taken(&card, texts, rest);
    }
    if shown && let Some(all) = step.pointer("/Move/what/Each").and_then(Value::as_array) {
        // The card put somewhere if it is of the kind.
        let filter = of_kind(all, top)?;
        (keys(&step["Move"]) == 2).then_some(())?;
        let to = place(&step["Move"]["to"])?;
        let puts = ["it", "that card"].map(|it| format!("put {it} {to}"));
        texts = join(&texts, &kinds(&filter, &puts));
        return match &rest[1..] {
            [] => Some(texts),
            [last] if card.stays(last) => Some(texts),
            [last] => {
                let to = card.put(last, false)?;
                Some(join(&texts, &[format!("Otherwise, put it {to}")]))
            }
            _ => None,
        };
    }
    // One or more kinds asked, each with what happens.
    let mut asked: Option<&[Value]> = None;
    let mut may = None;
    while let Some(branch) = rest.first().and_then(|step| step.get("If")) {
        let (filter, holds) = card.asked(branch.get("condition")?)?;
        let (what, puts) = card.branch(branch.get("then")?.as_array()?)?;
        if holds {
            texts = join(&texts, &kinds(filter, &what));
            if let Some(other) = branch.get("otherwise") {
                let (other, _) = card.branch(other.as_array()?)?;
                let other: Vec<String> = other
                    .iter()
                    .map(|what| format!("Otherwise, {what}"))
                    .collect();
                texts = join(&texts, &other);
                asked = None;
            } else {
                asked = Some(filter);
            }
            may = puts;
        } else {
            // "Otherwise" is said of the kind asked just before.
            (asked.take() == Some(filter)).then_some(())?;
            let other: Vec<String> = what
                .iter()
                .map(|what| format!("Otherwise, {what}"))
                .collect();
            texts = join(&texts, &other);
            may = None;
        }
        rest = &rest[1..];
        if texts.len() > 200 {
            return None;
        }
    }
    match (rest, may) {
        ([], _) => Some(texts),
        // The card that may be put somewhere goes elsewhere if it is still there.
        ([last], Some(to)) if bound(&last["Move"]["what"]).is_none() => {
            let then = card.put(last, true)?;
            Some(join(&texts, &otherwise(to, false, then)))
        }
        _ => None,
    }
    .filter(|texts| texts.iter().any(|text| text.contains(". ")))
}

/// The filter of a selector of the card in the library, without the card itself.
fn of_kind(all: &[Value], top: &str) -> Option<Vec<Value>> {
    let it = json!({ "Is": { "Bound": top } });
    all.contains(&it).then_some(())?;
    let filter: Vec<Value> = all
        .iter()
        .filter(|pred| **pred != it && **pred != json!({ "In": "Library" }))
        .cloned()
        .collect();
    (!filter.is_empty()).then_some(filter)
}

/// The card that may be taken if it is of a kind: "If it's a creature card, you may reveal it and put it into your hand.
/// If you don't put the card into your hand, you may put it into your graveyard."
fn taken(card: &Card<'_>, texts: Vec<String>, steps: &[Value]) -> Option<Vec<String>> {
    let (choose, mut rest) = steps.split_first()?;
    let choose = choose.get("Choose")?;
    let one = json!({ "min": 0, "max": 1 });
    (keys(choose) == 3 && choose.get("count") == Some(&one)).then_some(())?;
    let filter = of_kind(choose.pointer("/from/Each")?.as_array()?, card.top)?;
    let kept = choose.get("as")?.as_str()?;
    let shown = rest.first() == Some(&json!({ "Reveal": { "what": { "Bound": kept } } }));
    if shown {
        rest = &rest[1..];
    }
    let (take, rest) = rest.split_first()?;
    // Whether the card was taken: its new self is none, or none was chosen.
    let picked = |op: u64| json!({ "CountOf": { "subject": { "Bound": kept }, "selector": filter, "op": "Eq", "right": op } });
    let (to, left) = if let Some(branch) = take.get("If") {
        (keys(branch) == 2 && branch.get("condition") == Some(&picked(1))).then_some(())?;
        let [step] = branch.get("then")?.as_array()?.as_slice() else {
            return None;
        };
        (card.put(step, true)?, vec![picked(0)])
    } else {
        let step = take.get("Move")?;
        let moved = step.get("as");
        (bound(step.get("what")?) == Some(kept) && keys(step) == 2 + usize::from(moved.is_some()))
            .then_some(())?;
        let left = moved.map(|moved| {
            json!({ "CountOf": { "subject": { "Bound": moved }, "selector": [], "op": "Eq", "right": 0 } })
        });
        (place(step.get("to")?)?, left.into_iter().collect())
    };
    let what: Vec<String> = if !shown {
        vec![format!("you may put it {to}")]
    } else if to == "into your hand" {
        vec![format!("you may reveal it and put it {to}")]
    } else {
        return None;
    };
    let texts = join(&texts, &kinds(&filter, &what));
    let rest = match rest {
        [first, more @ ..] if card.stays(first) => more,
        _ => rest,
    };
    let last = match rest {
        [] => return Some(texts),
        [last] => last,
        _ => return None,
    };
    if let Some(then) = card.put(last, false) {
        return Some(join(&texts, &otherwise(to, false, then)));
    }
    let branch = last.get("If")?;
    (keys(branch) == 2 && left.contains(branch.get("condition")?)).then_some(())?;
    let then = branch.get("then")?.as_array()?;
    if let [step] = then.as_slice() {
        if let Some(then) = card.put(step, true) {
            return Some(join(&texts, &otherwise(to, false, then)));
        }
        if let Some([inner]) = step
            .pointer("/May/effects")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            && keys(&step["May"]) == 1
            && let Some(then) = card.put(inner, true)
        {
            return Some(join(&texts, &otherwise(to, true, then)));
        }
    }
    let place = to.trim_end_matches(" tapped");
    let sentences: Vec<String> = alone(card.ability, then, &[card.top, kept])?
        .iter()
        .map(|text| {
            format!(
                "If you didn't put a card {place} this way, {}",
                lowered(text.trim_end_matches('.'))
            )
        })
        .collect();
    Some(join(&texts, &sentences))
}
