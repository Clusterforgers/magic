//! clw: steps in a row that have nothing to do with each other, each run of them in its own sentence: "Mill two cards.
//! You may put a permanent card from among the milled cards into your hand. You gain 2 life." A run is written as a
//! spell of its own, the first one with the ability's head, so a later run never names what an earlier one bound,
//! targeted or was triggered by: a pronoun would be needed for it, and the writers of pronouns say it. What limits the
//! ability ("Activate only as a sorcery.") stays after the last run.

use serde_json::{Value, json};

use crate::ability::Ability;

/// The most steps of an ability said run by run.
const CLW_STEPS: usize = 6;

/// The most wordings of one run.
const CLW_RUN: usize = 6;

/// The most wordings of all runs together.
const CLW_MOST: usize = 192;

/// The words of the data that name what only the ability around a run, or a step before it, knows: the event's objects
/// and amounts, what a step did, chose or paid.
const AROUND: [&str; 17] = [
    "Triggering",
    "Dealer",
    "Against",
    "ThisWay",
    "Destroyed",
    "Exiled",
    "PhasedOut",
    "Chosen",
    "Chooser",
    "DieResult",
    "Affected",
    "Candidate",
    "Defending",
    "Attacked",
    "Paid",
    "Remember",
    "Asker",
];

/// The sentences after an ability's steps that limit it.
const LIMITS: [&str; 5] = [
    " Activate ",
    " This ability triggers only",
    " Do this only",
    " Any player may activate",
    " This ability costs ",
];

/// Adds the wordings of an ability of several runs of steps no other writer words.
pub(super) fn clw_compose_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !texts.is_empty() || !super::written_memo::outer() || super::written_memo::in_parts() {
        return;
    }
    let steps = ability.effects().len();
    if !(2..=CLW_STEPS).contains(&steps) {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let Some(head) = ["Spell", "Triggered", "Activated", "Loyalty"]
        .into_iter()
        .find(|head| value.get(head).is_some())
    else {
        return;
    };
    let Some(effects) = value[head]["effects"].as_array().cloned() else {
        return;
    };
    let targets = value[head]
        .get("targets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let all = Parts {
        value: &value,
        head,
        effects: &effects,
        targets: &targets,
    };
    // The wordings of the steps up to each place, a run at a time.
    let mut upto: Vec<Vec<String>> = vec![Vec::new(); steps + 1];
    for end in 1..=steps {
        for start in (0..end).rev() {
            if (start, end) == (0, steps) || (start > 0 && upto[start].is_empty()) {
                continue;
            }
            let runs = all.run(start, end, written);
            if start == 0 {
                let own: Vec<String> = runs.into_iter().take(CLW_RUN).collect();
                upto[end].extend(own);
                continue;
            }
            let mut more = Vec::new();
            for before in upto[start].iter().take(CLW_RUN) {
                for run in runs.iter().take(CLW_RUN) {
                    more.extend(after(before, run));
                }
            }
            upto[end].extend(more);
            upto[end].truncate(CLW_MOST);
        }
    }
    texts.append(&mut upto[steps]);
}

/// The parts of an ability said run by run.
struct Parts<'a> {
    /// The ability.
    value: &'a Value,
    /// Its kind.
    head: &'a str,
    /// Its steps.
    effects: &'a [Value],
    /// Its targets.
    targets: &'a [Value],
}

impl Parts<'_> {
    /// The wordings of the steps from `start` to `end`: with the ability's head for the first run, as a spell for a later
    /// one; none when the run names what the steps before it or the ability around it know.
    fn run(&self, start: usize, end: usize, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
        let mut run = self.effects[start..end].to_vec();
        let said = Value::Array(run.clone()).to_string();
        let mut targets = Vec::new();
        for (index, target) in self.targets.iter().enumerate() {
            let here = names_target(&run, index);
            let elsewhere = names_target(&self.effects[..start], index)
                || names_target(&self.effects[end..], index);
            if !here {
                continue;
            }
            // A target of two runs is named again by a pronoun, one that looks at another target by both.
            if elsewhere || target.to_string().contains("\"Target\"") {
                return Vec::new();
            }
            if target.to_string().contains("\"earlier\"") {
                return Vec::new();
            }
            renumber(&mut run, index, targets.len());
            targets.push(target.clone());
        }
        // The targets are chosen in the order they are named.
        if start > 0
            && (AROUND.iter().any(|word| said.contains(word)) || self.bound_before(start, &said))
        {
            return Vec::new();
        }
        let twin = if start == 0 {
            let mut twin = self.value.clone();
            twin[self.head]["effects"] = Value::Array(run);
            if targets.is_empty() {
                if let Some(body) = twin[self.head].as_object_mut() {
                    body.remove("targets");
                }
            } else {
                twin[self.head]["targets"] = Value::Array(targets);
            }
            twin
        } else {
            json!({ "Spell": { "targets": targets, "effects": run } })
        };
        let Ok(twin) = serde_json::from_value::<Ability>(twin) else {
            return Vec::new();
        };
        let mut texts = super::clw_wordings::clw_written(&twin, written);
        texts.retain(|text| start == 0 || (text.ends_with(['.', '"']) && !text.contains('\n')));
        texts
    }

    /// Whether a run names something it did not bind itself.
    fn bound_before(&self, start: usize, said: &str) -> bool {
        let mut names = Vec::new();
        for step in &self.effects[..start] {
            bindings(step, &mut names);
        }
        names.iter().any(|name| {
            said.contains(&format!("\"{name}\"")) || said.contains(&format!("\"{name}~"))
        })
    }
}

/// The names the steps of the value bind.
fn bindings(value: &Value, names: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                match child {
                    Value::String(name) if key == "as" || key == "bind" => names.push(name.clone()),
                    _ => bindings(child, names),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| bindings(item, names)),
        _ => {}
    }
}

/// Whether the value holds the name anywhere.
fn holds(value: &Value, name: &Value) -> bool {
    value == name
        || match value {
            Value::Object(map) => map.values().any(|child| holds(child, name)),
            Value::Array(items) => items.iter().any(|item| holds(item, name)),
            _ => false,
        }
}

/// Whether the steps name the target `index`.
fn names_target(steps: &[Value], index: usize) -> bool {
    let name = json!({ "Target": index });
    steps.iter().any(|step| holds(step, &name))
}

/// The value with every `from` in it as `to`.
fn walk(value: &mut Value, from: &Value, to: &Value) {
    if value == from {
        *value = to.clone();
        return;
    }
    match value {
        Value::Object(map) => map.values_mut().for_each(|child| walk(child, from, to)),
        Value::Array(items) => items.iter_mut().for_each(|item| walk(item, from, to)),
        _ => {}
    }
}

/// The steps with the target `from` named as the target `to`.
fn renumber(steps: &mut [Value], from: usize, to: usize) {
    if from == to {
        return;
    }
    let (from, to) = (json!({ "Target": from }), json!({ "Target": to }));
    for step in steps {
        walk(step, &from, &to);
    }
}

/// The text with a later run's sentence after its steps, before a sentence that limits the ability: a sentence of its
/// own, also after "Then", or joined by ", then" to one sentence without a condition or a choice.
fn after(before: &str, run: &str) -> Vec<String> {
    let at = LIMITS
        .iter()
        .filter_map(|limit| before.rfind(limit))
        .min()
        .unwrap_or(before.len());
    let (steps, limit) = before.split_at(at);
    let lower = super::r5516_reflexive::r5516_lower_first(run);
    let mut found = vec![
        format!("{steps} {run}{limit}"),
        format!("{steps} Then {lower}{limit}"),
    ];
    let sentence = steps.rsplit(". ").next().unwrap_or(steps);
    let plain = |text: &str| {
        !["If ", "if ", " may ", "nless ", "therwise", "hen you do"]
            .iter()
            .any(|word| text.contains(word))
    };
    if let Some(open) = steps.strip_suffix('.')
        && plain(sentence)
        && plain(run)
        && !run.trim_end_matches('.').contains(". ")
    {
        found.push(format!("{open}, then {lower}{limit}"));
    }
    found
}
