//! What an effect reaches: whose hand, whose activation, the objects it took, how long a demand lasts and how much of an
//! amount is given out. Each of these plays as printed on a plain board and wrong with one more permanent on it.

use serde_json::Value;

use super::shape::{any, has, lists};
use super::text::Text;

/// Every group of objects a step names by a filter (`{"Each": [...]}`).
fn groups<'a>(step: &'a Value, found: &mut Vec<&'a Value>) {
    match step {
        Value::Object(map) => {
            for (key, value) in map {
                if key == "Each" {
                    found.push(value);
                } else {
                    groups(value, found);
                }
            }
        }
        Value::Array(list) => list.iter().for_each(|value| groups(value, found)),
        _ => {}
    }
}

/// Whether two steps of a list ask for the objects with a power, toughness or keyword each on its own: what the first
/// does may change who has it.
fn judged_twice(rules: &Value) -> bool {
    let mut hit = false;
    lists(rules, &mut |steps| {
        let mut before: Vec<&Value> = Vec::new();
        for step in steps {
            let mut named = Vec::new();
            groups(step, &mut named);
            named.retain(|group| {
                any(group, |key, value| {
                    key == "HasKeyword"
                        || (key == "Compare"
                            && value
                                .get("stat")
                                .is_some_and(|stat| stat == "Power" || stat == "Toughness"))
                })
            });
            hit = hit || named.iter().any(|group| before.contains(group));
            before.extend(named);
        }
    });
    hit
}

/// Whether the trigger lists the zones a permanent may leave for without dying, but not leaving the game.
fn stays_in_the_game(key: &str, value: &Value) -> bool {
    let goes = |zone: &str| {
        value.as_array().is_some_and(|list| {
            list.iter().any(|one| {
                one.pointer("/ZoneChange/to").is_some_and(|to| to == zone)
                    && one
                        .pointer("/ZoneChange/from")
                        .is_some_and(|from| from == "Battlefield")
            })
        })
    };
    key == "AnyOf" && goes("Hand") && goes("Exile") && goes("Library") && !goes("Outside")
}

/// A number worked out before counters are removed, read again after it as the number removed.
fn counted_before_the_removal(rules: &Value) -> bool {
    let mut hit = false;
    lists(rules, &mut |steps| {
        for (at, step) in steps.iter().enumerate() {
            let Some(count) = step
                .pointer("/RemoveCounters/count")
                .filter(|count| count.get("Bound").is_some())
            else {
                continue;
            };
            hit = hit
                || steps[at + 1..]
                    .iter()
                    .any(|later| any(later, |_, value| value == count));
        }
    });
    hit
}

/// Whether the two piles of a choice are told apart by whether something moved.
fn pile_by_what_moved(steps: &[Value]) -> bool {
    steps.windows(2).any(|pair| {
        pair[0]
            .pointer("/May/effects")
            .is_some_and(|effects| has(effects, "Library"))
            && pair[1]
                .pointer("/If/condition/Not")
                .is_some_and(|not| not == "Performed")
    }) && steps.iter().any(|step| {
        step.pointer("/Choose/rest_as").is_some()
            && step
                .pointer("/Choose/count/min")
                .is_some_and(|min| min == 0)
    })
}

/// What the words say an effect reaches and the rules do not.
pub(super) fn check(text: &Text, rules: &Value, found: &mut Vec<String>) {
    let mut report = |wrong: bool, message: &str| {
        if wrong {
            found.push(message.to_owned());
        }
    };
    report(
        (text.says("ability/abilities you activate")
            || text.says("ability/abilities * your opponents activate")
            || text.says("ability * you activate"))
            && any(rules, |key, value| {
                key == "CostModifier"
                    && value
                        .get("activating")
                        .is_some_and(|kind| kind == "Any" || kind == "Every")
                    && value.get("by").is_none()
            }),
        "who activates counts, not who controls the source (CR 602.2a): `by`",
    );
    report(
        text.says("your/their hand/hands")
            && !has(rules, "OwnedBy")
            && any(rules, |key, value| {
                key == "WasCast"
                    && value.get("from").is_some_and(|from| from == "Hand")
                    && value.get("by").is_none()
            }),
        "a spell cast from another player's hand is not cast from its caster's: `WasCast` with `by`",
    );
    report(
        (text.says("without dying") || text.says("if it didn't die"))
            && any(rules, stays_in_the_game),
        "a permanent that leaves the game with its owner leaves without dying (CR 603.6c): a move to `Outside`",
    );
    report(
        text.says("attack/attacks/block/blocks that/this combat if able")
            && any(rules, |key, value| {
                key == "Rule"
                    && value
                        .get("rule")
                        .is_some_and(|rule| has(rule, "MustAttack") || has(rule, "MustBlock"))
                    && value
                        .get("duration")
                        .is_some_and(|lasts| lasts == "UntilEndOfTurn")
            }),
        "what must happen this combat is not asked in a later one of the turn: `UntilEndOfCombat`",
    );
    report(
        text.says("distribute/divide/divided up to")
            && any(rules, |key, value| {
                key == "divide" && value.get("DividedUpTo").is_none()
            }),
        "less than the whole amount may be given out: `DividedUpTo`",
    );
    report(
        text.says("those/them/they") && judged_twice(rules),
        "the same objects are asked for by power, toughness or keyword again: `Bind` them first (CR 608.2c)",
    );
    report(
        text.says("removed this way") && counted_before_the_removal(rules),
        "a number worked out before the counters are removed is not the number removed: `R110RemovedThisWay`",
    );
    report(
        !text.has("difference")
            && any(rules, |key, value| {
                key == "Difference"
                    && value.get(0).is_some_and(Value::is_number)
                    && value.get(1).is_some_and(|other| {
                        other.get("Counters").is_some() || other.get("Bound").is_some()
                    })
            }),
        "past the number there is nothing left, not the distance to it: a `Sum` with a negative `Times`",
    );
    let mut piles = false;
    lists(rules, &mut |steps| {
        piles = piles || pile_by_what_moved(steps);
    });
    report(
        piles,
        "an empty pile moves nothing and is chosen all the same: `Either`, not `May` and `Not` `Performed`",
    );
    report(
        text.says("put into your hand this way")
            && any(rules, |key, value| {
                key == "CountOf"
                    && value.get("of").is_some_and(|of| of.get("Bound").is_some())
                    && value
                        .get("filter")
                        .and_then(Value::as_array)
                        .is_some_and(Vec::is_empty)
            }),
        "a commander put into the command zone instead is not in the hand (CR 903.9b): `In` `Hand`",
    );
}
