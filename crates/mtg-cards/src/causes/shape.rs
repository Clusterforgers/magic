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

/// A card attached right after it came onto the battlefield.
fn attached_late(first: &Value, second: &Value) -> bool {
    first.pointer("/Move/to/Battlefield").is_some() && second.get("Attach").is_some()
}

/// The top cards of a player's library looked at by the controller, for that player to choose from.
fn looks_for_another(first: &Value, second: &Value) -> bool {
    first
        .pointer("/LookAtTop/who")
        .is_some_and(|who| second.pointer("/Choose/who") == Some(who))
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

/// A choice among looked at cards of one kind only, whose rest a later step moves: the cards of another kind stay on top.
fn rest_of_one_kind(rules: &Value) -> bool {
    let mut hit = false;
    lists(rules, &mut |steps| {
        for (at, step) in steps.iter().enumerate() {
            let Some(choice) = step.get("Choose") else {
                continue;
            };
            let (Some(filters), Some(rest)) = (
                choice.pointer("/from/Each").and_then(Value::as_array),
                choice.get("rest_as").and_then(Value::as_str),
            ) else {
                continue;
            };
            let place = |filter: &Value| {
                filter.get("In").is_some()
                    || filter.get("OwnedBy").is_some()
                    || filter.pointer("/Is/Bound").is_some()
            };
            let moved = steps[at..]
                .iter()
                .any(|step| step.pointer("/Move/what") == Some(&bound(rest)));
            hit = hit
                || moved
                    && filters.contains(&serde_json::json!({"In": "Library"}))
                    && filters
                        .iter()
                        .any(|filter| filter.pointer("/Is/Bound").is_some())
                    && !filters.iter().all(place);
        }
    });
    hit
}

/// Whether the filter is met by the target `index` alone, or by it among others.
fn is_the_target(filter: &Value, index: usize) -> bool {
    filter.pointer("/Is/Target").and_then(Value::as_u64) == u64::try_from(index).ok()
        || filter
            .get("AnyOf")
            .and_then(Value::as_array)
            .is_some_and(|ways| ways.iter().any(|way| is_the_target(way, index)))
}

/// A target card in a graveyard that a step looks for among the permanents: a group without a zone is on the battlefield.
fn card_target_among_permanents(ability: &Value) -> bool {
    let Some(targets) = ability.get("targets").and_then(Value::as_array) else {
        return false;
    };
    let in_a_graveyard = |spec: &Value| {
        spec.pointer("/what/Object")
            .and_then(Value::as_array)
            .is_some_and(|filters| filters.contains(&serde_json::json!({"In": "Graveyard"})))
    };
    targets.iter().enumerate().any(|(index, spec)| {
        in_a_graveyard(spec)
            && ability.get("effects").is_some_and(|effects| {
                any(effects, |key, value| {
                    let filters = value.as_array().filter(|_| key == "Each");
                    filters.is_some_and(|filters| {
                        !filters.iter().any(|filter| has(filter, "In"))
                            && filters.iter().any(|filter| is_the_target(filter, index))
                    })
                })
            })
    })
}

/// The permanent that gave the ability asked for its controller after a step sacrificed it: nobody controls it then.
fn asks_the_gone_granter(rules: &Value) -> bool {
    let gone = serde_json::json!([{"Is": "Granter"}]);
    let asked = serde_json::json!({"ControllerOf": "Granter"});
    let mut hit = false;
    lists(rules, &mut |steps| {
        let left = steps
            .iter()
            .position(|step| step.pointer("/Sacrifice/filter") == Some(&gone));
        hit = hit || left.is_some_and(|at| steps[at + 1..].iter().any(|step| holds(step, &asked)));
    });
    hit
}

/// Subtypes of another card type given as creature types, so the permanent keeps what it was of that type.
fn sets_types_of_no_creature(key: &str, value: &Value) -> bool {
    const ARTIFACTS: [&str; 5] = ["Vehicle", "Equipment", "Treasure", "Food", "Clue"];
    key == "SetCreatureTypes" && ARTIFACTS.iter().any(|name| has(value, name))
}

/// Permanents a step tapped that then don't untap: the name holds only those it turned.
fn keeps_only_the_turned(first: &Value, second: &Value) -> bool {
    let name = first.pointer("/Tap/as").and_then(Value::as_str);
    name.is_some_and(|name| second.pointer("/Continuous/affected") == Some(&bound(name)))
        && second
            .pointer("/Continuous/mods")
            .is_some_and(|mods| has(mods, "DoesntUntap"))
}

/// A permanent chosen that a later step of the list sacrifices, where one that can't be sacrificed could be chosen.
fn chosen_to_be_sacrificed(rules: &Value) -> bool {
    let mut hit = false;
    lists(rules, &mut |steps| {
        for (at, step) in steps.iter().enumerate() {
            let Some(choice) = step.get("Choose") else {
                continue;
            };
            let Some(named) = choice.get("as").and_then(Value::as_str).map(bound) else {
                continue;
            };
            // Of two targets one is chosen and the other kept: the engine leaves out what can't be sacrificed and still
            // counts it as the other. A card of another zone is no permanent yet.
            if choice.get("rest_as").is_some()
                || choice.get("from").is_some_and(|from| {
                    has(from, "CanBeSacrificed")
                        || has(from, "This")
                        || any(from, |key, _| key == "In")
                })
            {
                continue;
            }
            let all_of_it = serde_json::json!([{ "Is": named }]);
            hit = hit
                || steps[at + 1..].iter().any(|later| {
                    any(later, |key, value| {
                        key == "Sacrifice"
                            && (value.get("what") == Some(&named)
                                || value.get("filter") == Some(&all_of_it))
                    })
                });
        }
    });
    hit
}

/// What the active player doesn't control, for "if it isn't that player's turn": a team shares its turn.
fn not_the_active_players(key: &str, value: &Value) -> bool {
    key == "Not" && *value == serde_json::json!({ "ControlledBy": "ActivePlayer" })
}

/// The shapes that are wrong by themselves.
fn alone(rules: &Value, found: &mut Vec<String>) {
    let mut report = |wrong: bool, message: &str| {
        if wrong {
            found.push(message.to_owned());
        }
    };
    report(
        in_a_row(rules, looks_for_another),
        "a player chooses among cards the controller looked at: `PlayerLooksAtTop` (CR 701.62a)",
    );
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
        rest_of_one_kind(rules),
        "the rest of a choice among cards of one kind holds no card of another kind: move the cards looked at",
    );
    report(
        any(rules, |_, value| card_target_among_permanents(value)),
        "a target card in a graveyard is looked for on the battlefield: name the target itself or its zone",
    );
    report(
        asks_the_gone_granter(rules),
        "the controller of the permanent that gave the ability is asked after it is sacrificed: bind it before",
    );
    report(
        any(rules, sets_types_of_no_creature),
        "artifact types are set as creature types (CR 205.3g): `Cle2SetArtifactTypes`",
    );
    report(
        !has(rules, "HexproofFrom")
            && any(rules, |key, value| {
                key == "HasKeyword" && (value == "Hexproof" || value == "Partner")
            }),
        "a keyword asked for without its variants (CR 702.11e, 702.124): `HasKeywordNamed`, or `KeywordsOf` to hand them on",
    );
    report(
        target_outside_its_group(rules),
        "a target with the greatest or least of a group names whose it is itself, not only in the group (CR 115.1)",
    );
}

/// The players and cards a word of the text means, played as more or fewer of them.
fn too_many_or_too_few(text: &Text, rules: &Value, found: &mut Vec<String>) {
    let mut report = |wrong: bool, message: &str| {
        if wrong {
            found.push(message.to_owned());
        }
    };
    report(
        text.says("their/controller's/player's opponents")
            && any(rules, |key, value| {
                key == "PlayersWhere"
                    && value.get("who").is_some_and(|who| who == "EachPlayer")
                    && value.pointer("/test/Not/Among").is_some()
            }),
        "a player's opponents are played as everyone else: a teammate is no opponent (CR 102.3): `OpponentsOf`",
    );
    report(
        text.says("search")
            && !text.says("up to")
            && !text.says("any number")
            && any(rules, |key, value| {
                key == "Search"
                    && value
                        .get("filter")
                        .and_then(Value::as_array)
                        .is_some_and(Vec::is_empty)
                    && value.pointer("/count/min") == Some(&serde_json::json!(0))
            }),
        "a search for a number of cards of any kind may find fewer: it finds as many as it can (CR 701.23d)",
    );
    report(
        chosen_to_be_sacrificed(rules),
        "a permanent that can't be sacrificed may be chosen for it (CR 701.21a): `CanBeSacrificed`",
    );
    report(
        text.says("for each opponent/player , you may")
            && has(rules, "PerPlayer")
            && any(rules, |key, value| {
                key == "May" && any(value, |key, _| key == "Target")
            }),
        "one yes or no stands for a choice for each player (CR 608.2d): `Choose` any number of the targets",
    );
    report(
        text.says("when this creature/permanent/~ dies")
            && !text.says("was/were a creature")
            && any(rules, |key, value| {
                key == "ZoneChange"
                    && value.get("what")
                        == Some(&serde_json::json!(["This", { "Type": "Creature" }]))
            }),
        "a permanent that names itself dies whatever it has become: `This` alone (CR 700.4)",
    );
    report(
        text.says("turn") && any(rules, not_the_active_players),
        "a teammate of the active player has the turn too (CR 805.4): `PlayersWhere` with `Not` `YourTurn`",
    );
    report(
        !text.says("tapped this way") && in_a_row(rules, keeps_only_the_turned),
        "what doesn't untap is only what the step turned: a permanent already tapped is meant too",
    );
}

/// The shapes a word of the text makes wrong.
#[expect(clippy::too_many_lines, reason = "one case after the other")]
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
        text.says("onto/to the battlefield attached to") && in_a_row(rules, attached_late),
        "it enters attached, it is not attached afterwards: `BattlefieldAttached` (CR 303.4f)",
    );
    report(
        counts_on_the_source(text, rules),
        "counters on each creature affected are counted on the source: `Affected`, not `This`",
    );
    report(
        text.says("becomes a/an _ * creature")
            && !["still", "addition", "artifact", "land", "lands"]
                .iter()
                .any(|word| text.has(word))
            && !text.says("enchantment creature")
            && holds(rules, &serde_json::json!({ "AddType": "Creature" }))
            && !has(rules, "SetTypes"),
        "it becomes a creature and is no longer what it was: `SetTypes`, not `AddType` (CR 205.1a)",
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
    too_many_or_too_few(text, rules, found);
    with_the_text(text, rules, found);
}
