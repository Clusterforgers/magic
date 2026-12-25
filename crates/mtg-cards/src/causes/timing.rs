//! When an ability triggers, how often, for whom and for how long: the words of the text against the same part of the
//! rules.

use serde_json::Value;

use super::shape::{any, each, has, lists};
use super::text::Text;

/// The fields of every `key` at any depth.
fn all<'a>(rules: &'a Value, key: &str) -> Vec<&'a Value> {
    let mut found = Vec::new();
    each(rules, &mut |name, inner| {
        if name == key {
            found.push(inner);
        }
    });
    found
}

/// Whether a field is given as true.
fn is_true(value: &Value, field: &str) -> bool {
    value.get(field) == Some(&Value::Bool(true))
}

/// "At the beginning of your upkeep" more often than the rules have a step of one player.
fn everyones_step(text: &Text, rules: &Value) -> bool {
    let steps = all(rules, "StepBegins");
    let whose = steps
        .iter()
        .filter(|step| step.get("whose").is_some())
        .count();
    let said = text
        .times("at the beginning of your upkeep/end/draw/turn/first/second/precombat/postcombat")
        + text.times("at the beginning of each of your upkeeps/turns/main/end")
        + text.times("at the beginning of combat on your turn")
        + text.times("at the beginning of your next upkeep/end/turn");
    whose < steps.len() && whose < said
}

/// A condition in front of the act that is not asked again as the ability resolves: "if you control ..., ...".
fn asked_once(text: &Text, rules: &Value) -> bool {
    let said: usize = [
        "you control",
        "you have",
        "you've",
        "an opponent",
        "a player",
        "another",
        "it's attacking/tapped/untapped",
        "~ is in your graveyard",
        "this card/creature is in your graveyard",
        "that player controls/has",
        "defending player",
    ]
    .iter()
    .flat_map(|asked| {
        // Up to the comma after the event: "Whenever a creature dies, if ...".
        ["when", "whenever", "at"].map(|start| text.openings(start, &format!("if {asked}")))
    })
    .sum();
    let asked = ["Triggered", "Reflexive", "DelayedTrigger"]
        .iter()
        .flat_map(|key| all(rules, key))
        .filter(|trigger| {
            trigger.get("if").is_some()
                || trigger.get("intervening_if").is_some()
                || trigger.get("limit").is_some()
                || trigger
                    .get("when")
                    .is_some_and(|when| has(when, "nth") || has(when, "State"))
        })
        .count();
    said > asked
}

/// A condition asked again as the ability resolves, in a text with no word that asks for one.
fn asked_again(text: &Text, rules: &Value) -> bool {
    // What a level, a solved case or a harnessed stone has, and what can't change until the ability resolves.
    const FIXED: [&str; 11] = [
        "AtTrigger",
        "EnteredAs",
        "CastWith",
        "Level",
        "Solved",
        "Harnessed",
        "Crewed",
        "YourTurn",
        "AdditionalPaid",
        "Attached",
        "Graveyard",
    ];
    // A block of a leveler ("LEVEL 2-3") asks for its level counters.
    const ASKS: [&str; 13] = [
        "level", "if", "unless", "while", "during", "first", "second", "third", "only", "except",
        "last", "station", "warp",
    ];
    if ASKS.iter().any(|word| text.has(word)) || text.says("as long as") || text.says("other than")
    {
        return false;
    }
    rules.as_array().is_some_and(|abilities| {
        abilities.iter().any(|ability| {
            let Some(trigger) = ability.get("Triggered") else {
                return false;
            };
            trigger.get("if").is_some_and(|condition| {
                !FIXED.iter().any(|word| has(condition, word))
                    && condition.pointer("/Compare/left").and_then(Value::as_str)
                        != Some("Triggering")
                    && condition
                        .pointer("/Matches/subject")
                        .and_then(Value::as_str)
                        != Some("This")
            })
        })
    })
}

/// A step the event happened in ("whenever you untap a permanent during your untap step") asked for again as the
/// ability resolves: nothing resolves in an untap step.
fn step_asked_again(text: &Text, rules: &Value) -> bool {
    !text.has("if")
        && all(rules, "Triggered").iter().any(|trigger| {
            trigger
                .get("if")
                .is_some_and(|condition| outside_at_trigger(condition, "Step"))
        })
}

/// Whether a key stands in a condition outside `AtTrigger`.
fn outside_at_trigger(condition: &Value, wanted: &str) -> bool {
    match condition {
        Value::Object(fields) => fields.iter().any(|(key, inner)| {
            key == wanted || key != "AtTrigger" && outside_at_trigger(inner, wanted)
        }),
        Value::Array(items) => items.iter().any(|item| outside_at_trigger(item, wanted)),
        _ => false,
    }
}

/// A delayed trigger that goes on for the rest of the game where the text ends it.
fn never_ends(text: &Text, rules: &Value) -> bool {
    text.says("until end of turn , whenever")
        && all(rules, "DelayedTrigger").iter().any(|trigger| {
            trigger.get("once") == Some(&Value::Bool(false))
                && !is_true(trigger, "this_turn")
                && trigger.get("until").is_none()
        })
}

/// Two choices put onto the battlefield one after the other where the text puts them there together.
fn enters_in_two(text: &Text, rules: &Value) -> bool {
    let mut hit = false;
    let as_one = [
        "put/puts/return/returns them/both onto/to the battlefield",
        "put/puts/return/returns those cards onto/to the battlefield",
    ];
    if text.says("and/or * onto the battlefield") || as_one.iter().any(|words| text.says(words)) {
        lists(rules, &mut |steps| {
            let onto: Vec<_> = steps
                .iter()
                .filter_map(|step| step.pointer("/Move/to"))
                .filter(|to| has(to, "Battlefield"))
                .collect();
            hit = hit || matches!(onto.as_slice(), [first, second, ..] if first == second);
        });
    }
    hit
}

/// Objects counted among themselves by what they share: each shares it with itself.
fn shares_with_itself(rules: &Value) -> bool {
    all(rules, "CountOf").iter().any(|count| {
        let of = count.get("subject").or_else(|| count.get("of"));
        let filter = count.get("selector").or_else(|| count.get("filter"));
        of.is_some_and(|of| of.get("Bound").is_some())
            && filter.and_then(Value::as_array).is_some_and(|filter| {
                filter.iter().filter_map(Value::as_object).any(|one| {
                    one.iter()
                        .any(|(key, with)| key.starts_with("Shares") && Some(with) == of)
                })
            })
    })
}

/// How often damage triggers when several sources or several players are part of one event (CR 603.2c).
fn once_per_event(text: &Text, rules: &Value, found: &mut Vec<String>) {
    let triggers: Vec<_> = all(rules, "Triggered")
        .iter()
        .filter_map(|trigger| trigger.get("when"))
        .collect();
    if text.says("is dealt damage")
        && triggers.iter().any(|when| {
            when.get("DealsDamage")
                .and_then(|damage| damage.get("source"))
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty)
        })
    {
        found.push(
            "`is dealt damage` triggers once for each source of one event: `Batch` (CR 603.2c)"
                .to_owned(),
        );
    }
    if (text.says("damage to your opponents")
        || text.says("damage to one or more of your opponents")
        || text.says("damage to one or more opponents/players"))
        && triggers
            .iter()
            .any(|when| when.pointer("/Batch/DealsDamage").is_some())
    {
        found.push(
            "one trigger for each opponent dealt damage, the text has one for all of them: `AllPlayers` (CR 603.2c)"
                .to_owned(),
        );
    }
    if text.says("first time")
        && all(rules, "Triggered").iter().any(|trigger| {
            trigger.pointer("/when/CountersPut").is_some()
                && trigger.pointer("/if/Compare/right") == Some(&Value::from(1))
                && trigger.pointer("/if/Compare/op").and_then(Value::as_str) == Some("Eq")
        })
    {
        found.push(
            "two counters put at once are the first time too: count the batch (CR 603.2c)"
                .to_owned(),
        );
    }
}

/// How often a permission or a mode is given, and when it is chosen.
fn permissions(text: &Text, rules: &Value) -> Option<&'static str> {
    let once: Vec<_> = all(rules, "MayCast")
        .into_iter()
        .filter(|cast| is_true(cast, "once"))
        .collect();
    if text.says("once each turn")
        && once
            .iter()
            .any(|cast| !is_true(cast, "any_turn") && !has(cast, "YourTurn"))
    {
        return Some("`once each turn` is played as once during each of your turns: `any_turn`");
    }
    if (text.says("once during each of your turns") || text.says("once on each of your turns"))
        && once.iter().any(|cast| is_true(cast, "any_turn"))
    {
        return Some("`once during each of your turns` is played in every turn");
    }
    let plays = |cast: &&Value| is_true(cast, "play");
    if !["play", "plays", "played"]
        .iter()
        .any(|word| text.words.iter().any(|said| said == word))
        && all(rules, "CastFromZone").iter().any(plays)
    {
        return Some(
            "a card the text only lets be cast can be played as a land (CR 305.1): no `play`",
        );
    }
    if text.modes > 1
        && (text.says("choose/chooses one/two") || text.says("choose up to one/two/three"))
        && has(rules, "OneOf")
        && !has(rules, "Modal")
    {
        return Some(
            "the mode is chosen as it resolves, not as it is put on the stack: `Modal` (CR 700.2)",
        );
    }
    None
}

/// The findings about timing.
pub(super) fn check(text: &Text, rules: &Value, found: &mut Vec<String>) {
    let mut report = |wrong: bool, message: &str| {
        if wrong {
            found.push(message.to_owned());
        }
    };
    report(
        everyones_step(text, rules),
        "a step of yours triggers in the turn of every player: `whose`",
    );
    report(
        asked_once(text, rules),
        "a condition right after the event is not asked again as the ability resolves: `if` (CR 603.4)",
    );
    report(
        asked_again(text, rules) || step_asked_again(text, rules),
        "a condition no word of the text asks for is asked again as the ability resolves: `AtTrigger`",
    );
    report(
        never_ends(text, rules),
        "a trigger the text ends with the turn goes on for the rest of the game",
    );
    report(
        enters_in_two(text, rules),
        "what the text puts onto the battlefield together enters one after the other (CR 608.2c)",
    );
    report(
        shares_with_itself(rules),
        "each of the counted objects shares it with itself",
    );
    report(
        text.says("for as long as you control")
            && has(rules, "WhileSourceOnBattlefield")
            && !has(rules, "WhileYouControlSource")
            && !has(rules, "WhileYouControlSourceTapped"),
        "`for as long as you control` lasts while it is on the battlefield: `WhileYouControlSource`",
    );
    report(
        text.says("when you do") && has(rules, "Instead") && !has(rules, "Reflexive"),
        "what follows `when you do` happens inside the replacement: `Reflexive` (CR 603.12)",
    );
    report(
        text.says("you/you've attacked with")
            && any(rules, |key, value| {
                key == "Tally"
                    && value.get("event").and_then(Value::as_str) == Some("Attacked")
                    && value.get("who").and_then(Value::as_str) == Some("EachPlayer")
                    && !has(value, "ControlledBy")
            }),
        "the attacks of every player count, the text counts yours",
    );
    report(
        text.says("cast another spell")
            && any(rules, |key, value| {
                key == "Compare"
                    && value.get("right") == Some(&Value::from(2))
                    && value
                        .get("left")
                        .is_some_and(|left| has(left, "SpellCast") && !has(left, "Other"))
            }),
        "`another spell` is played as two spells: a copy of this one was not cast (CR 707.10)",
    );
    report(
        (text.says("attacking that player/opponent") || text.says("attacking the player"))
            && any(rules, |key, value| {
                (key == "JoinAttack" || is_true(value, "attacking"))
                    && value.get("against").is_none()
            }),
        "its controller chooses whom it attacks, the text says whom: `against` (CR 508.4)",
    );
    once_per_event(text, rules, found);
    found.extend(permissions(text, rules).map(str::to_owned));
}
