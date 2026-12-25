//! Shapes of rules that are wrong whatever the card says, or that one word of its text makes wrong.

use serde_json::Value;

use super::text::Text;

/// Every key with its value, at any depth.
pub(super) fn each<'a>(value: &'a Value, seen: &mut impl FnMut(&'a str, &'a Value)) {
    match value {
        Value::Object(fields) => {
            for (key, inner) in fields {
                seen(key, inner);
                each(inner, seen);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| each(item, seen)),
        _ => {}
    }
}

/// Whether any key with its value at any depth passes.
pub(super) fn any(value: &Value, test: impl Fn(&str, &Value) -> bool) -> bool {
    let mut hit = false;
    each(value, &mut |key, inner| hit = hit || test(key, inner));
    hit
}

/// Whether the value or one inside it is `wanted`.
fn holds(value: &Value, wanted: &Value) -> bool {
    value == wanted
        || match value {
            Value::Object(fields) => fields.values().any(|inner| holds(inner, wanted)),
            Value::Array(items) => items.iter().any(|item| holds(item, wanted)),
            _ => false,
        }
}

/// Whether the word is a value or a key anywhere.
pub(super) fn has(value: &Value, word: &str) -> bool {
    match value {
        Value::String(text) => text == word,
        Value::Object(fields) => fields
            .iter()
            .any(|(key, inner)| key == word || has(inner, word)),
        Value::Array(items) => items.iter().any(|item| has(item, word)),
        _ => false,
    }
}

/// `{"Bound": name}`.
fn bound(name: &str) -> Value {
    serde_json::json!({ "Bound": name })
}

/// The lists of steps that run one after the other, at any depth: what a `Together` holds happens at once.
pub(super) fn lists<'a>(rules: &'a Value, seen: &mut impl FnMut(&'a [Value])) {
    match rules {
        Value::Object(fields) => {
            for (key, inner) in fields {
                if key == "Together" {
                    continue;
                }
                if let ("effects" | "then" | "otherwise" | "paid" | "unpaid", Value::Array(steps)) =
                    (key.as_str(), inner)
                {
                    seen(steps);
                }
                lists(inner, seen);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| lists(item, seen)),
        _ => {}
    }
}

/// Whether a step moves its cards onto the battlefield.
fn arrives(to: Option<&Value>) -> bool {
    to.is_some_and(|to| {
        has(to, "Battlefield") || has(to, "BattlefieldAttached") || has(to, "R6502BattlefieldAs")
    })
}

/// What a step takes from where it is, and the name it gives the cards: `Destroy`, `Exile`, `Move`, `Sacrifice`.
fn leaves(step: &Value) -> Option<(&Value, Option<&str>)> {
    ["Destroy", "Exile", "Move", "Sacrifice"]
        .iter()
        .find_map(|act| {
            let step = step.get(act)?;
            if *act == "Move" && arrives(step.get("to")) {
                return None;
            }
            Some((step.get("what")?, step.get("as").and_then(Value::as_str)))
        })
}

/// An attachment, a block, a band, a controller or a name asked of what an earlier step of the list moved away. A target
/// is read as it last was, the name a step gives is the card where it went.
fn asks_what_left(text: &Text, rules: &Value) -> Option<String> {
    let name_of_a_permanent = text.says(
        "name as that/the artifact/aura/creature/enchantment/land/permanent/planeswalker/token",
    );
    let mut found = None;
    lists(rules, &mut |steps| {
        let mut gone: Vec<Value> = Vec::new();
        for step in steps {
            for left in &gone {
                let of_it = |key: &str, value: &Value| match key {
                    "AttachedTo" | "BlockedBy" | "Blocks" | "BandedWith" => value == left,
                    "SharesName" => {
                        name_of_a_permanent && value == left && value.get("Bound").is_some()
                    }
                    "HasAttached" => holds(value, left),
                    "Matches" => {
                        value.get("subject") == Some(left)
                            && left.get("Bound").is_some()
                            && value
                                .get("selector")
                                .is_some_and(|selector| has(selector, "ControlledBy"))
                    }
                    _ => false,
                };
                each(step, &mut |key, value| {
                    if of_it(key, value) {
                        found = Some(format!(
                            "`{key}` is asked of what an earlier step moved away (CR 400.7): ask before the move, or read \
                             it as it last was"
                        ));
                    }
                });
            }
            if let Some((what, name)) = leaves(step)
                && !has(what, "In")
            {
                gone.push(what.clone());
                gone.extend(name.map(bound));
            }
        }
    });
    found
}

/// Two steps in a row that pass a test.
fn in_a_row(rules: &Value, test: impl Fn(&Value, &Value) -> bool) -> bool {
    let mut hit = false;
    lists(rules, &mut |steps| {
        hit = hit
            || steps
                .windows(2)
                .any(|pair| matches!(pair, [first, second] if test(first, second)));
    });
    hit
}

/// Types, colors or a size given for good right after a card came onto the battlefield.
fn becomes_late(first: &Value, second: &Value) -> bool {
    let (Some(moved), Some(change)) = (first.get("Move"), second.get("Continuous")) else {
        return false;
    };
    let Some(name) = moved.get("as").and_then(Value::as_str) else {
        return false;
    };
    arrives(moved.get("to"))
        && change.get("affected") == Some(&bound(name))
        && change.get("duration").and_then(Value::as_str) == Some("Forever")
        && change
            .get("mods")
            .and_then(Value::as_array)
            .is_some_and(|mods| {
                mods.iter().any(|one| {
                    [
                        "AddSubtype",
                        "AddType",
                        "SetPT",
                        "AddColors",
                        "SetTypes",
                        "SetColors",
                        "SetCreatureTypes",
                    ]
                    .iter()
                    .any(|key| one.get(key).is_some())
                })
            })
}

/// Counters put on a token right after it was created, or on a card right after it came onto the battlefield, also
/// behind a condition ("if its mana cost contains {X}, it enters with ...").
fn counters_late(first: &Value, second: &Value) -> bool {
    if let Some(Value::Array(then)) = second.pointer("/If/then") {
        return then.iter().any(|step| counters_late(first, step));
    }
    let token = first.get("CreateToken");
    let moved = first.get("Move").filter(|moved| arrives(moved.get("to")));
    let on = second.pointer("/PutCounters/on");
    token
        .or(moved)
        .and_then(|made| made.get("as"))
        .and_then(Value::as_str)
        .is_some_and(|name| on == Some(&bound(name)))
        || moved.is_some() && on.is_some_and(|on| on.get("Arrived").is_some())
}

/// A target that has the greatest or least of a group ("target creature you control with the greatest power"), where
/// only the group says whose it is: another player's creature would do.
fn target_outside_its_group(rules: &Value) -> bool {
    let whose = |filter: &Value| filter.get("ControlledBy").is_some();
    any(rules, |key, value| {
        let (true, Some(filters)) = (key == "Object", value.as_array()) else {
            return false;
        };
        let group = filters.iter().find_map(|filter| {
            let among = filter.get("GreatestAmong").or(filter.get("LeastAmong"))?;
            among.get("group")?.as_array()
        });
        group.is_some_and(|group| group.iter().any(whose)) && !filters.iter().any(whose)
    })
}

/// "Each creature gets +1/+1 for each counter on it", counted on the source.
fn counts_on_the_source(text: &Text, rules: &Value) -> bool {
    text.says("each * gets * for each * counter/counters on it")
        && any(rules, |key, value| {
            key == "Static"
                && value.pointer("/affected/Each").is_some()
                && value.get("mods").is_some_and(|mods| {
                    any(mods, |key, value| {
                        key == "Counters" && value.get("on").is_some_and(|on| on == "This")
                    })
                })
        })
}

/// A search from the top that reveals, with what it found exiled right after.
fn reveals_then_exiles(first: &Value, second: &Value) -> bool {
    first.get("RevealUntil").is_some_and(|reveal| {
        let what = second.get("Exile").and_then(|exile| exile.get("what"));
        ["as", "revealed_as"].iter().any(|name| {
            reveal
                .get(*name)
                .and_then(Value::as_str)
                .is_some_and(|name| what == Some(&bound(name)))
        })
    })
}

/// Cards moved one by one if their total is small enough, where the choice itself has the limit.
fn total_after_the_choice(value: &Value) -> bool {
    let left = value.pointer("/condition/Compare/left/Total/of/0/Is");
    let right = value.pointer("/condition/Compare/right");
    let op = value
        .pointer("/condition/Compare/op")
        .and_then(Value::as_str);
    left.is_some_and(|left| left.get("Bound").is_some())
        && right.is_some_and(Value::is_number)
        && matches!(op, Some("Le" | "Lt"))
        && value.pointer("/then/0/Move/what") == left
}

/// The shapes that are wrong by themselves.
fn alone(rules: &Value, found: &mut Vec<String>) {
    let mut report = |wrong: bool, message: &str| {
        if wrong {
            found.push(message.to_owned());
        }
    };
    report(
        any(rules, |key, value| {
            key == "If" && total_after_the_choice(value)
        }),
        "the total is asked after the choice: a limit on a total belongs to the choice (CR 608.2d)",
    );
    report(
        any(rules, |key, value| {
            key == "CountOf"
                && value.get("of").is_some_and(|of| of.get("Target").is_some())
                && value.get("filter") == Some(&serde_json::json!([{"In": "Battlefield"}]))
        }),
        "targets are counted by what is still on the battlefield: an act counts what it did (CR 608.2h)",
    );
    report(
        in_a_row(rules, |first, second| {
            first.get("Forget").is_some() && second.get("RememberValue").is_some()
        }),
        "a value is forgotten and then remembered: remembering again already replaces it, and a refused choice loses it",
    );
    report(
        in_a_row(rules, becomes_late),
        "what the permanent is as it enters is given after it entered (CR 614.12): `R6502BattlefieldAs`",
    );
    report(
        target_outside_its_group(rules),
        "a target with the greatest or least of a group names whose it is itself, not only in the group (CR 115.1)",
    );
}

/// The shapes a word of the text makes wrong.
fn with_the_text(text: &Text, rules: &Value, found: &mut Vec<String>) {
    let mut report = |wrong: bool, message: &str| {
        if wrong {
            found.push(message.to_owned());
        }
    };
    report(
        has(rules, "AnyType") && !text.says("any type"),
        "mana of any type may be spent, the text allows any color (CR 609.4b)",
    );
    report(
        any(rules, |key, value| key == "spend_as" && value == "AnyColor")
            && text.says("any type")
            && !text.says("any color"),
        "mana of any color may be spent, the text allows any type (CR 609.4b)",
    );
    report(
        text.says("another/other player/players")
            && (has(rules, "Opponents") || has(rules, "Opponent"))
            && !text.says("opponent/opponents/opponent's/opponents'")
            && !has(rules, "Other")
            && !has(rules, "OtherPlayers"),
        "another player is played as an opponent: a teammate is one too (CR 102.2)",
    );
    report(
        text.says("cast/casts * if able")
            && any(rules, |key, value| {
                key == "CastFromZone" && value.get("must") != Some(&Value::Bool(true))
            }),
        "the text demands the cast (`if able`), the rules offer it: `must`",
    );
    report(
        !text.says("except * haste")
            && any(rules, |key, value| {
                key == "CopyOf"
                    && value.get("except").is_some_and(|except| {
                        holds(except, &serde_json::json!({"AddKeyword": "Haste"}))
                    })
            }),
        "the copy has haste as a copiable value, the text gives it to the token (CR 707.2)",
    );
    report(
        text.says("shuffle/shuffles ~")
            && any(rules, |key, value| {
                key == "Count" && value == &serde_json::json!(["This"])
            }),
        "a shuffle hangs on the source still being where it was, which the text does not ask",
    );
    report(
        text.says("created")
            && any(rules, |key, value| {
                key == "Tally"
                    && value.get("event").and_then(Value::as_str) == Some("Entered")
                    && has(value, "Token")
            }),
        "tokens created are counted as tokens that entered: another player can have created them (CR 111.2)",
    );
    report(
        text.says("power/toughness/value less than the/its/that/this/~")
            && !text.says("less than or equal")
            && has(rules, "Le")
            && !has(rules, "Lt")
            && !has(rules, "Below"),
        "`less than` is played as `less than or equal`",
    );
    report(
        text.says("an opponent controls/has more")
            && any(rules, |key, value| {
                matches!(key, "ControlledBy" | "OwnedBy") && value == "Opponents"
            })
            && !has(rules, "Largest")
            && !has(rules, "PlayersWhere"),
        "what one opponent must have more of is added up over all of them",
    );
    report(
        text.says("creature type/types")
            && any(rules, |key, value| key == "stat" && value == "Subtypes"),
        "creature types are read as subtypes: a land or artifact type counts too (CR 205.3)",
    );
    report(
        (text.says("token/tokens * with _ counter/counters on it/them")
            || text.says("token/tokens * with _ _ counter/counters on it/them")
            || text.says("it enters with a number of * counter/counters on it")
            || text.says("copy * enters with * counter/counters on it")
            || text.says("onto/to the battlefield with * counter/counters on it/them"))
            && in_a_row(rules, counters_late),
        "it enters with its counters, it is not given them afterwards (CR 122.6, 614.1c)",
    );
    report(
        counts_on_the_source(text, rules),
        "counters on each creature affected are counted on the source: `Affected`, not `This`",
    );
    report(
        text.says("exile/exiles cards from the top") && in_a_row(rules, reveals_then_exiles),
        "cards exiled until one is found are revealed and exiled in two steps: `ExileUntil`",
    );
}

/// The shapes that are wrong.
pub(super) fn check(text: &Text, rules: &Value, found: &mut Vec<String>) {
    found.extend(asks_what_left(text, rules));
    alone(rules, found);
    with_the_text(text, rules, found);
}
