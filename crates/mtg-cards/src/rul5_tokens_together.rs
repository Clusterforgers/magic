//! What one verb of a sentence does several times happens at the same time: "create a Food token and a Treasure token"
//! and "deals 4 damage to any target and 2 damage to you" are one instruction each, so what triggers on one or more
//! tokens entering sees them all, and a source with lifelink gains life once (CR 608.2c, 603.2c, 120.3f). Two sentences
//! are two instructions.

use std::borrow::Cow;

use serde_json::{Value, json};

use crate::ability::Ability;

/// Which steps a text does several of with one verb.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AtOnce {
    /// "Create a ... token and a ... token."
    tokens: bool,
    /// "Deals N damage to ... and M damage to ...".
    damage: bool,
}

impl AtOnce {
    /// What the sentences of the text do several times with one verb; what stands in quotes or parentheses is not read.
    pub(crate) fn of(text: &str) -> Self {
        let mut plain = String::with_capacity(text.len());
        let (mut quoted, mut depth) = (false, 0_u32);
        for c in text.chars() {
            match c {
                '"' => quoted = !quoted,
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ if quoted || depth > 0 => {}
                _ => plain.push(c.to_ascii_lowercase()),
            }
        }
        let mut found = Self::default();
        for sentence in plain.split(['.', '\n']) {
            let words: Vec<&str> = sentence
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect();
            let next = |at: usize| words.get(at + 1).copied();
            found.tokens |= twice(&words, "create", |at| words[at].starts_with("token"));
            found.damage |= twice(&words, "deal", |at| {
                words[at] == "damage" && next(at) == Some("to")
            });
        }
        found
    }

    /// Whether there is nothing to join.
    pub(crate) fn none(self) -> bool {
        self == Self::default()
    }

    /// The step of the kinds told of, with who does it: steps of the same key are joined.
    fn key(self, step: &Value) -> Option<(&'static str, Option<&Value>)> {
        if let Some(made) = step.get("CreateToken").filter(|_| self.tokens) {
            return Some(("CreateToken", made.get("who")));
        }
        let dealt = step.get("DealDamage").filter(|_| self.damage)?;
        Some(("DealDamage", dealt.get("source")))
    }
}

/// Whether one use of the verb, "create" or "creates", is followed by two of the words asked for before the next use.
fn twice(words: &[&str], verb: &str, is: impl Fn(usize) -> bool) -> bool {
    let mut seen = None;
    for (at, word) in words.iter().enumerate() {
        if word
            .strip_prefix(verb)
            .is_some_and(|rest| matches!(rest, "" | "s"))
        {
            seen = Some(0);
        } else if is(at) {
            seen = seen.map(|count| count + 1);
        }
        if seen == Some(2) {
            return true;
        }
    }
    false
}

/// The ability with each run of steps of one kind by the same player or source made one batch.
pub(crate) fn joined(ability: &Ability, at_once: AtOnce) -> Cow<'_, Ability> {
    let whole = serde_json::to_value(ability).ok().and_then(|mut value| {
        join(&mut value, at_once)
            .then(|| serde_json::from_value(value).ok())
            .flatten()
    });
    whole.map_or(Cow::Borrowed(ability), Cow::Owned)
}

/// Joins the runs in every list of the value; whether there was one.
fn join(value: &mut Value, at_once: AtOnce) -> bool {
    match value {
        Value::Object(fields) => {
            let mut any = false;
            for (name, inside) in fields.iter_mut() {
                any |= name != "Together" && join(inside, at_once);
            }
            any
        }
        Value::Array(steps) => {
            let mut any = false;
            for step in steps.iter_mut() {
                any |= join(step, at_once);
            }
            let mut out: Vec<Value> = Vec::with_capacity(steps.len());
            let mut run: Vec<Value> = Vec::new();
            for step in steps.drain(..) {
                if run
                    .last()
                    .is_some_and(|last| at_once.key(last) != at_once.key(&step))
                {
                    any |= run.len() > 1;
                    out.extend(batch(&mut run));
                }
                if at_once.key(&step).is_some() {
                    run.push(step);
                } else {
                    out.push(step);
                }
            }
            any |= run.len() > 1;
            out.extend(batch(&mut run));
            *steps = out;
            any
        }
        _ => false,
    }
}

/// The run as one step, which leaves it empty.
fn batch(run: &mut Vec<Value>) -> Vec<Value> {
    let steps = std::mem::take(run);
    if steps.len() > 1 {
        vec![json!({"Together": {"effects": steps}})]
    } else {
        steps
    }
}

#[cfg(test)]
mod tests {
    //! Goal: tokens that one sentence creates and damage that one sentence deals are one batch, those of two sentences, two players or two sources are not.
    use rstest::rstest;

    use super::*;

    const BOTH: AtOnce = AtOnce {
        tokens: true,
        damage: true,
    };

    #[rstest]
    #[case::two("Create a Food token and a Treasure token.", (true, false))]
    #[case::list("When it dies, create a Clue token, a Food token, and a Treasure token.", (true, false))]
    #[case::with("Create a 1/1 token with \"This token dies.\" and a 2/2 token.", (true, false))]
    #[case::another("Target player creates a Food token and a Clue token.", (true, false))]
    #[case::two_sentences("Create a Food token. Create a Treasure token.", (false, false))]
    #[case::two_lines("Create a Food token.\nCreate a Treasure token.", (false, false))]
    #[case::two_verbs("Create a Food token, then create a Treasure token.", (false, false))]
    #[case::quoted("Create a token with \"Create a Food token and a Clue token.\"", (false, false))]
    #[case::one("Create two Food tokens.", (false, false))]
    #[case::damage("~ deals 4 damage to any target and 2 damage to you.", (false, true))]
    #[case::three("~ deals 1 damage to any target, 2 damage to another target, and 3 damage to a third target.", (false, true))]
    #[case::one_of_damage("~ deals 3 damage to any target and you gain 3 life.", (false, false))]
    #[case::damage_twice("~ deals 1 damage to any target, then it deals 1 damage to you.", (false, false))]
    #[case::damage_apart("~ deals 1 damage to any target. It deals 1 damage to you.", (false, false))]
    #[case::prevented("~ deals 2 damage to you. Prevent the next 2 damage that would be dealt to you.", (false, false))]
    #[case::both("~ deals 1 damage to you and 1 damage to any target. Create a Food token and a Clue token.", (true, true))]
    fn one_verb_with_several_of_its_things(#[case] text: &str, #[case] one: (bool, bool)) {
        let found = AtOnce::of(text);
        assert_eq!((found.tokens, found.damage), one);
        assert_eq!(found.none(), one == (false, false));
    }

    fn made(who: Option<&str>) -> Value {
        let mut step = json!({"CreateToken": {"token": {"Predefined": "food"}}});
        if let Some(who) = who {
            step["CreateToken"]["who"] = json!(who);
        }
        step
    }

    fn dealt(source: &str) -> Value {
        json!({"DealDamage": {"source": source, "to": "You", "amount": 1}})
    }

    #[rstest]
    #[case::pair(json!([made(None), made(None)]), BOTH, true)]
    #[case::between(json!([{"Draw": {}}, made(None), made(None), {"Draw": {}}]), BOTH, true)]
    #[case::apart(json!([made(None), {"Draw": {}}, made(None)]), BOTH, false)]
    #[case::two_players(json!([made(None), made(Some("Opponents"))]), BOTH, false)]
    #[case::done(json!([{"Together": {"effects": [made(None), made(None)]}}]), BOTH, false)]
    #[case::damage(json!([dealt("This"), dealt("This")]), BOTH, true)]
    #[case::two_sources(json!([dealt("This"), dealt("Attached")]), BOTH, false)]
    #[case::two_kinds(json!([dealt("This"), made(None)]), BOTH, false)]
    #[case::only_tokens_asked(json!([dealt("This"), dealt("This")]), AtOnce { damage: false, ..BOTH }, false)]
    #[case::only_damage_asked(json!([made(None), made(None)]), AtOnce { tokens: false, ..BOTH }, false)]
    fn steps_in_a_row_of_one_kind_are_joined(
        #[case] mut steps: Value,
        #[case] at_once: AtOnce,
        #[case] any: bool,
    ) {
        let before = steps.clone();
        assert_eq!(join(&mut steps, at_once), any);
        assert_eq!(steps != before, any);
        for step in ["CreateToken", "DealDamage"] {
            let count = |value: &Value| value.to_string().matches(step).count();
            assert_eq!(count(&steps), count(&before));
        }
    }
}
