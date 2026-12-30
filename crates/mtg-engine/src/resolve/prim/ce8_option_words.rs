//! The words of single effects of an option the writer of abilities has none for: what is played, what loses its
//! abilities, damage and life counted from a card, a pile, an odd or even number, something done only if it can be.

use serde_json::{Value, json};

use mtg_cards::effect::Effect;

/// The words of the only effect of the option, or of a pair that is said in one breath.
pub(super) fn label(effects: &[Effect]) -> Option<String> {
    let value = serde_json::to_value(effects).ok()?;
    pair(&value).or_else(|| match value.as_array()?.as_slice() {
        [one] => single(one),
        _ => None,
    })
}

/// The words of what is done instead when the player who is asked can't do the first thing.
fn instead(value: &Value) -> Option<String> {
    others(value).map(|said| said.replace(" damage to it", " damage to them"))
}

/// The words of the effects by the engine's other writers, without a capital.
fn others(value: &Value) -> Option<String> {
    let effects: Vec<Effect> = serde_json::from_value(value.clone()).ok()?;
    let crate::choose::ChoiceOption::Label(said) = super::w2d_villainous::w2d_label(&effects, "")
    else {
        return None;
    };
    (!said.is_empty()).then(|| lower(&said))
}

/// The text with a small first letter.
fn lower(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_lowercase().chain(chars).collect())
}

/// Whether the filter lists exactly these parts, in any order.
fn is_all(filter: &Value, parts: &[Value]) -> bool {
    filter.as_array().is_some_and(|list| {
        list.len() == parts.len() && parts.iter().all(|part| list.contains(part))
    })
}

/// Whether the value names a single thing or player: a target, a bound name, the event's object.
fn is_one(value: &Value) -> bool {
    value == "Triggering"
        || value.as_object().is_some_and(|map| {
            map.len() == 1 && (map.contains_key("Target") || map.contains_key("Bound"))
        })
}

/// The player `who` in the words of a sentence, with whether the verb is of the third person.
fn player(who: &Value) -> Option<(&'static str, bool)> {
    match who.as_str() {
        Some("You") => return Some(("you", false)),
        Some("Opponents") => return Some(("each opponent", true)),
        Some("EachPlayer") => return Some(("each player", true)),
        Some(_) => return None,
        None => {}
    }
    if is_one(who) {
        Some(("that player", true))
    } else if who.pointer("/OwnerOf").is_some() {
        Some(("its owner", true))
    } else if who.pointer("/ControllerOf").is_some() {
        Some(("its controller", true))
    } else {
        None
    }
}

/// Where damage goes; a target may be a player or an object.
fn hit(to: &Value) -> Option<String> {
    if to.get("Target").is_some() {
        return Some("the target".to_owned());
    }
    player(to).map(|(said, _)| said.to_owned())
}

/// "equal to ...": what an amount counts.
fn amount(value: &Value) -> Option<String> {
    if let Some(stat) = value.get("Stat") {
        let of = &stat["of"];
        return Some(match (stat["stat"].as_str()?, of) {
            ("Power", of) if of == "This" => "its power".to_owned(),
            ("ManaValue", of) if of == &json!({ "Bound": "milled" }) => {
                "the total mana value of those cards".to_owned()
            }
            ("ManaValue", of) if is_one(of) => "that card's mana value".to_owned(),
            _ => return None,
        });
    }
    if value.pointer("/Total/stat")? == "ManaValue" {
        return Some("the total mana value of those cards".to_owned());
    }
    None
}

/// "The number of cards in that player's hand".
fn hand(value: &Value) -> bool {
    value.get("Count").is_some_and(|filter| {
        filter.as_array().is_some_and(|parts| {
            parts.len() == 2
                && parts.contains(&json!({ "In": "Hand" }))
                && parts
                    .iter()
                    .any(|part| part.get("OwnedBy").is_some_and(is_one))
        })
    })
}

/// Whether `test` compares a number of the candidate with twice its half rounded down: "an odd number" or "an even
/// number", with the number.
fn parity(test: &Value) -> Option<(&'static str, &'static str)> {
    let stat = test.pointer("/Test/left/Stat")?;
    let half = test.pointer("/Test/right/Times/of/Half")?;
    let whole = test.pointer("/Test/right/Times/by")? == &json!(2)
        && half["up"] == json!(false)
        && half.pointer("/of/Stat")? == stat
        && stat["of"] == "Candidate";
    let kind = match test.pointer("/Test/op")?.as_str()? {
        "Ne" => "odd",
        "Eq" => "even",
        _ => return None,
    };
    let number = match stat["stat"].as_str()? {
        "Power" => "power",
        "ManaValue" => "mana value",
        _ => return None,
    };
    whole.then_some((kind, number))
}

/// "Each creature with an odd power".
fn odd_or_even(what: &Value) -> Option<String> {
    let [creature, test] = what.get("Each")?.as_array()?.as_slice() else {
        return None;
    };
    let (kind, number) = parity(test)?;
    (creature == &json!({ "Type": "Creature" })).then(|| format!("creature with {kind} {number}"))
}

/// The words of two effects said together.
fn pair(value: &Value) -> Option<String> {
    let list = value.as_array()?;
    let [first, rest @ ..] = list.as_slice() else {
        return None;
    };
    // A pile of cards exiled face down and one exiled face up: one is lost, the other is the player's.
    if !rest.is_empty()
        && first.pointer("/Move/to") == Some(&json!("Graveyard"))
        && let Some(lost) = first.pointer("/Move/what/Bound").and_then(Value::as_str)
    {
        return match lost {
            "down" => Some("Put the face-down pile into the graveyard".to_owned()),
            "up" => Some("Put the face-up pile into the graveyard".to_owned()),
            _ => None,
        };
    }
    // "Sacrifices a nonland permanent. If they can't, ...".
    if let [then] = rest
        && then.pointer("/If/condition") == Some(&json!({ "Not": "Performed" }))
        && let Some(instead) = then.pointer("/If/then")
    {
        let first = others(&json!([first]))?;
        return Some(format!(
            "{}. If they can't, {}",
            capital(&first),
            self::instead(instead)?
        ));
    }
    // A card chosen in a hand to be exiled or put into play as far as it fits.
    if let Some(from) = first.pointer("/Choose/from/Each") {
        let name = json!({ "Bound": first.pointer("/Choose/as")? });
        if first.pointer("/Choose/count").is_some() {
            return None;
        }
        return match rest {
            [act] if act.pointer("/Exile/what") == Some(&name) && from.as_array()?.contains(&json!({ "In": "Hand" })) => {
                let nonland = from.as_array()?.contains(&json!({ "Not": { "Type": "Land" } }));
                let until = match act.pointer("/Exile/duration").and_then(Value::as_str) {
                    Some("WhileSourceOnBattlefield") => " until ~ leaves the battlefield",
                    None => "",
                    Some(_) => return None,
                };
                Some(format!("Exile {} card you choose from that player's hand{until}", if nonland { "a nonland" } else { "a" }))
            }
            [act] if act.pointer("/Move/what") == Some(&name) && act.pointer("/Move/to/Library/place").is_some() => {
                let (said, _) = first.pointer("/Choose/who").map_or(Some(("you", false)), player)?;
                let in_hand = from.as_array()?.contains(&json!({ "In": "Hand" }));
                match act.pointer("/Move/to/Library/place")?.as_str()? {
                    "Top" if in_hand => Some(format!("{} puts a card from their hand on top of their library", capital(said))),
                    "Shuffled" if from.as_array()?.contains(&json!({ "Type": "Creature" })) => {
                        Some(format!("{} shuffles a creature they own into their library", capital(said)))
                    }
                    _ => None,
                }
            }
            [show, act] if show.pointer("/Reveal/what") == Some(&name) && act.pointer("/Move/to/Battlefield").is_some() => {
                Some("Reveal a card from your hand and put it onto the battlefield if it's a creature card".to_owned())
            }
            [gain, tap, join]
                if gain.pointer("/Continuous/mods/0/SetController").is_some()
                    && tap.pointer("/Tap/what") == Some(&name)
                    && join.pointer("/JoinAttack/what") == Some(&name) =>
            {
                Some("Gain control of a creature defending player controls until end of turn. It's tapped and attacking".to_owned())
            }
            _ => None,
        };
    }
    None
}

/// The text with a capital first letter.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

/// The words of one effect.
fn single(effect: &Value) -> Option<String> {
    let (name, body) = effect.as_object()?.iter().next()?;
    match name.as_str() {
        "Rule" => played(body),
        "Tap" | "Untap" => tapped(name, &body["what"]),
        "DealDamage" => {
            let to = hit(&body["to"])?;
            if hand(&body["amount"]) {
                return Some(format!(
                    "Deals damage to {to} equal to the number of cards in their hand"
                ));
            }
            Some(format!(
                "Deals damage to {to} equal to {}",
                amount(&body["amount"])?
            ))
        }
        "LoseLife" => lost(body),
        "Discard" if hand(&body["count"]) => Some(format!(
            "{} discards their hand",
            capital(player(&body["who"])?.0)
        )),
        "Sacrifice" => {
            // All the permanents but as many as the number chosen.
            let all = body.pointer("/count/Sum/0/Count").is_some();
            let but = body.pointer("/count/Sum/1/Times")?;
            let chosen = but["by"] == json!(-1) && but.pointer("/of/ChosenAs").is_some();
            let (said, third) = player(&body["who"])?;
            let verb = if third { "sacrifices" } else { "sacrifice" };
            (all && chosen)
                .then(|| format!("{} {verb} all but that many permanents", capital(said)))
        }
        "Draw" => (body.pointer("/count/Sum/1") == Some(&json!(-1))).then(|| {
            let (said, third) = player(&body["who"]).unwrap_or(("you", false));
            let verb = if third { "draws" } else { "draw" };
            format!("{} {verb} that many cards minus one", capital(said))
        }),
        "If" => if_they_can(body),
        "Pay" => paid(body),
        "Move" => moved(body),
        "Exile" => {
            let filter = body.pointer("/what/Each")?.as_array()?;
            let but_one = (filter.iter()).any(|part| part.pointer("/Not/Is").is_some_and(is_one));
            (filter.len() == 2 && filter.contains(&json!({ "Type": "Creature" })) && but_one)
                .then(|| "Exile all other creatures".to_owned())
        }
        "PutCounters" => {
            let kind = body["counter"].as_str()?;
            (is_one(&body["on"]) && body.pointer("/count/AnyCounters").is_some())
                .then(|| format!("Put that many {kind} counters on it"))
        }
        "Continuous" => lasting(body),
        "Reveal" if body["what"] == "Triggering" => Some("Reveal it".to_owned()),
        "Reveal" => match body.pointer("/what/Bound")?.as_str()? {
            "pile1" => Some("The first pile".to_owned()),
            "pile2" => Some("The second pile".to_owned()),
            _ => None,
        },
        "Bind" => match body["as"].as_str()? {
            "tops" => Some("Put it on top of its owner's library".to_owned()),
            "bottoms" => Some("Put it on the bottom of its owner's library".to_owned()),
            _ => None,
        },
        "CastFromZone" if body["free"] == json!(true) => {
            if is_one(&body["what"]) {
                return Some("Cast it without paying its mana cost".to_owned());
            }
            is_all(
                body.pointer("/what/Each")?,
                &[json!({ "In": "Hand" }), json!({ "OwnedBy": "You" })],
            )
            .then(|| "Cast a spell from your hand without paying its mana cost".to_owned())
        }
        _ => rarer(name, body),
    }
}

/// The words of one effect of the kinds few options have.
fn rarer(name: &str, body: &Value) -> Option<String> {
    match name {
        "ExileUntil" => (is_all(&body["filter"], &[json!({ "Not": { "Type": "Land" } })])).then(|| {
            let (said, third) = player(&body["who"]).unwrap_or(("you", false));
            if third {
                format!("{} exiles cards from the top of their library until they exile a nonland card", capital(said))
            } else {
                "Exile cards from the top of your library until you exile a nonland card".to_owned()
            }
        }),
        "AddMana" => {
            let mana = body.pointer("/mana/Fixed")?.as_array()?;
            let first = mana.first()?;
            let (said, third) = player(body.get("who").unwrap_or(&json!("You")))?;
            let color = first.as_str()?.to_lowercase();
            (body["times"] == "X" && mana.iter().all(|one| one == first)).then(|| {
                let verb = if third { "adds" } else { "add" };
                let each = match mana.len() {
                    1 => "one",
                    2 => "two",
                    3 => "three",
                    _ => "that much",
                };
                format!("{} {verb} {each} {color} mana for each artifact sacrificed", capital(said))
            })
        }
        "Seek" => {
            let compare = body.pointer("/filter/0/Compare")?;
            let than = match compare["op"].as_str()? {
                "Gt" => "greater",
                "Lt" => "lesser",
                _ => return None,
            };
            (compare["stat"] == "ManaValue" && is_one(compare.pointer("/to/Stat/of")?))
                .then(|| format!("Seek a card with {than} mana value"))
        }
        "RepeatEach" => {
            let [hit_by] = body["effects"].as_array()?.as_slice() else {
                return None;
            };
            let each = json!({ "Bound": body["as"] });
            let by = hit_by.pointer("/DealDamage/source")? == &each;
            let own = is_all(
                body.pointer("/over/Each")?,
                &[json!({ "Type": "Artifact" }), json!({ "Type": "Creature" }), json!({ "ControlledBy": "You" })],
            );
            let much = hit_by.pointer("/DealDamage/amount")?.as_i64()?;
            let to = hit(hit_by.pointer("/DealDamage/to")?)?;
            (by && own).then(|| format!("Each artifact creature you control deals {much} damage to {to}"))
        }
        "DelayedTrigger" => {
            let then = others(&body["effects"])?;
            match body.pointer("/when/StepBegins/step")?.as_str()? {
                "EndCombat" => Some(format!("At end of combat, {then}")),
                "Upkeep" => Some(format!("At the beginning of your next upkeep, {then}")),
                _ => None,
            }
        }
        "FlipCoin" => Some("Flip a coin".to_owned()),
        "CreateToken" => {
            let token = body.pointer("/token/Sized/token")?;
            let counted = body.pointer("/token/Sized/size/AnyCounters")? == "This";
            counted.then(|| {
                format!("Create an X/X {} token, where X is the number of counters on ~", token["name"].as_str().unwrap_or("creature"))
            })
        }
        "TurnFaceUp" => Some("Turn that creature face up".to_owned()),
        "LookAtFaceDown" => Some("Look at the face-down pile".to_owned()),
        _ => None,
    }
}

/// "You may play that card this turn".
fn played(body: &Value) -> Option<String> {
    let may = body.pointer("/rule/MayCast")?;
    let this_turn = body["duration"] == "UntilEndOfTurn";
    (this_turn && is_one(&may["only"])).then(|| {
        let verb = if may["play"] == json!(true) {
            "play"
        } else {
            "cast"
        };
        format!("You may {verb} that card this turn")
    })
}

/// "Tap all untapped creatures that share a creature type with it".
fn tapped(name: &str, what: &Value) -> Option<String> {
    let filter = what.get("Each")?.as_array()?;
    let state = if name == "Tap" { "untapped" } else { "tapped" };
    let rest: Vec<&Value> = filter
        .iter()
        .filter(|part| !matches!(part.as_str(), Some("Tapped" | "Untapped")))
        .collect();
    let what = match rest.as_slice() {
        [kind, shared]
            if **kind == json!({ "Type": "Creature" }) && shared.get("SharesSubtype").is_some() =>
        {
            "creatures that share a creature type with it"
        }
        [chosen, by]
            if chosen.get("ChosenAs").is_some() && by.get("ControlledBy").is_some_and(is_one) =>
        {
            "permanents of the chosen type that player controls"
        }
        _ => return None,
    };
    Some(format!("{name} all {state} {what}"))
}

/// Life lost by a player, a number, the number chosen or the mana value of cards.
fn lost(body: &Value) -> Option<String> {
    let (said, third) = player(body.get("who").unwrap_or(&json!("You")))?;
    let verb = if third { "loses" } else { "lose" };
    let said = capital(said);
    if let Some(much) = body["amount"].as_i64() {
        return Some(format!("{said} {verb} {much} life"));
    }
    if body.pointer("/amount/ChosenAs").is_some() {
        return Some(format!("{said} {verb} that much life"));
    }
    if body.pointer("/amount/TallyTotal/stat") == Some(&json!("Power")) {
        return Some(format!(
            "{said} {verb} life equal to the total power of those that died"
        ));
    }
    Some(format!(
        "{said} {verb} life equal to {}",
        amount(&body["amount"])?
    ))
}

/// "Discards a card. If they can't, ..." and "remove a charge counter from ~. When you do, ...".
fn if_they_can(body: &Value) -> Option<String> {
    let condition = body["condition"].to_string();
    let then = &body["then"];
    if condition.contains("\"Hand\"") {
        let done = others(then)?;
        return Some(match body.get("otherwise") {
            Some(instead) => format!(
                "{}. If they can't, {}",
                capital(&done),
                self::instead(instead)?
            ),
            None => capital(&done),
        });
    }
    let kind = body.pointer("/then/0/RemoveCounters/counter")?.as_str()?;
    let modes = body
        .pointer("/then/1/Reflexive/effects/0/Modal/modes")?
        .as_array()?;
    let said: Option<Vec<String>> = modes.iter().map(|mode| others(&mode["effects"])).collect();
    Some(format!(
        "Remove a {kind} counter from ~. When you do, choose: {}",
        said?.join(", or ")
    ))
}

/// "Sacrifice another nonland permanent" of a payment that is asked for.
fn paid(body: &Value) -> Option<String> {
    let [part] = body["cost"].as_array()?.as_slice() else {
        return None;
    };
    let filter = part.pointer("/Sacrifice/filter")?.as_array()?;
    let nonland = filter.contains(&json!({ "Not": { "Type": "Land" } }));
    let another = filter
        .iter()
        .any(|part| part.pointer("/Not/Is").is_some_and(is_one));
    (filter.len() == 2 && nonland && another)
        .then(|| "Sacrifice another nonland permanent".to_owned())
}

/// Cards that move together: creatures of odd power, what was chosen, the spell itself.
fn moved(body: &Value) -> Option<String> {
    let (what, to) = (&body["what"], &body["to"]);
    let hand = to == "Hand";
    if hand && let Some(which) = odd_or_even(what) {
        return Some(format!("Return each {which} to its owner's hand"));
    }
    if what.get("Bound").is_some()
        && to.pointer("/Library/place") == Some(&json!("Bottom"))
        && to.pointer("/Library/order") == Some(&json!("Chosen"))
    {
        return Some("Put them on the bottom of your library in any order".to_owned());
    }
    if hand && what == "This" {
        return Some("Return ~ to its owner's hand".to_owned());
    }
    if is_one(what) && to.pointer("/Library/place") == Some(&json!("Top")) {
        return Some("Put it on top of its owner's library".to_owned());
    }
    if what.get("Union").is_some() {
        return Some(if hand {
            "Put them into your hand".to_owned()
        } else if to.get("Battlefield").is_some() {
            "Put them onto the battlefield".to_owned()
        } else {
            return None;
        });
    }
    if hand
        && what
            .get("Each")?
            .as_array()?
            .iter()
            .any(|part| part.get("Is").is_some_and(is_one))
    {
        return Some("Return it to its owner's hand".to_owned());
    }
    None
}

/// What becomes of a creature: its size, colors and types, or creatures that can't block.
fn lasting(body: &Value) -> Option<String> {
    let mods = body["mods"].as_array()?;
    let until = match body["duration"].as_str()? {
        "UntilEndOfTurn" => " until end of turn",
        "Forever" => "",
        "UntilYourNextUpkeep" => " until your next upkeep",
        _ => return None,
    };
    if let Some(which) = odd_or_even(&body["affected"]) {
        return (mods.as_slice() == [json!("CantBlock")])
            .then(|| format!("Each {which} can't block this turn"));
    }
    if let [gained] = mods.as_slice()
        && let Some(keyword) = gained.pointer("/AddKeyword/Macro")
    {
        let name = keyword["name"].as_str()?;
        return Some(format!(
            "Gains {name} {}{until}",
            keyword["amount"].as_u64()?
        ));
    }
    if !is_one(&body["affected"]) {
        return None;
    }
    let part = |key: &str| mods.iter().find_map(|change| change.get(key));
    let size = part("SetPT")?;
    let words = |key: &str| -> String {
        part(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let known = mods.iter().all(|change| {
        change == "LoseAbilities"
            || ["SetPT", "SetColors", "SetCreatureTypes", "SetTypes"]
                .iter()
                .any(|key| change.get(key).is_some())
    });
    let bare = if mods.contains(&json!("LoseAbilities")) {
        " and loses all abilities"
    } else {
        ""
    };
    known.then(|| {
        format!(
            "Becomes a {}/{} {} {} {}{bare}{until}",
            size["power"],
            size["toughness"],
            words("SetColors").to_lowercase(),
            words("SetCreatureTypes"),
            words("SetTypes").to_lowercase()
        )
    })
}

#[cfg(test)]
mod tests {
    //! Goal: an option the writer of abilities has no words for says what it does: what is played, tapped, lost, put away or gained, what is done if a player can't, and which of two piles or numbers it takes; an effect without words here gives none.
    use rstest::rstest;

    use super::super::w2d_villainous::w2d_label;
    use super::*;
    use crate::choose::ChoiceOption;

    #[rstest]
    #[case::a_card_to_play(
        r#"[{"Rule":{"duration":"UntilEndOfTurn","rule":{"MayCast":{"from":"Exile","only":{"Bound":"impulse"},"play":true}}}}]"#,
        "You may play that card this turn"
    )]
    #[case::tapped_by_a_shared_type(
        r#"[{"Tap":{"what":{"Each":[{"Type":"Creature"},"Untapped",{"SharesSubtype":"Triggering"}]}}}]"#,
        "Tap all untapped creatures that share a creature type with it"
    )]
    #[case::a_sacrifice_or_else(
        r#"[{"Sacrifice":{"filter":[{"Not":{"Type":"Land"}}],"who":{"Bound":"opponent"}}},{"If":{"condition":{"Not":"Performed"},"then":[{"DealDamage":{"amount":{"Stat":{"of":"This","stat":"Power"}},"to":{"Bound":"opponent"}}}]}}]"#,
        "That player sacrifices a nonland permanent. If they can't, ~ deals X damage to them, where X is ~'s power"
    )]
    #[case::damage_by_a_mana_value(
        r#"[{"DealDamage":{"amount":{"Stat":{"of":{"Bound":"exiled"},"stat":"ManaValue"}},"to":{"Target":0}}}]"#,
        "Deals damage to the target equal to that card's mana value"
    )]
    #[case::all_but_the_one_chosen(
        r#"[{"Exile":{"what":{"Each":[{"Type":"Creature"},{"Not":{"Is":{"Bound":"card"}}}]}}},{"DealDamage":{"amount":13,"to":"You"}}]"#,
        "Exile all other creatures. ~ deals 13 damage to you"
    )]
    #[case::another_creature_for_good(
        r#"[{"Continuous":{"affected":{"Bound":"it"},"duration":"Forever","mods":[{"SetPT":{"power":1,"toughness":1}},{"SetColors":["White"]},{"SetCreatureTypes":["Human"]},{"SetTypes":["Creature"]},"LoseAbilities"]}}]"#,
        "Becomes a 1/1 white Human creature and loses all abilities"
    )]
    #[case::a_payment_of_another_permanent(
        r#"[{"Pay":{"cost":[{"Sacrifice":{"filter":[{"Not":{"Is":{"Target":0}}},{"Not":{"Type":"Land"}}]}}],"unpaid":[{"LoseLife":{"amount":3,"who":{"ControllerOf":{"Target":0}}}}],"who":{"ControllerOf":{"Target":0}}}}]"#,
        "Sacrifice another nonland permanent"
    )]
    #[case::a_discard_or_else(
        r#"[{"If":{"condition":{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":{"Bound":"opponent"}}]},"op":"Ge","right":1}},"otherwise":[{"DealDamage":{"amount":3,"to":{"Bound":"opponent"}}}],"then":[{"Discard":{"who":{"Bound":"opponent"}}}]}}]"#,
        "That player discards a card. If they can't, ~ deals 3 damage to them"
    )]
    #[case::a_whole_hand(
        r#"[{"Discard":{"as":"discarded","count":{"Count":[{"In":"Hand"},{"OwnedBy":{"Bound":"opp"}}]},"who":{"Bound":"opp"}}},{"Draw":{"count":{"Sum":[{"Bound":"discarded~moved"},-1]},"who":{"Bound":"opp"}}}]"#,
        "That player discards their hand. That player draws that many cards minus one"
    )]
    #[case::damage_by_a_hand(
        r#"[{"DealDamage":{"amount":{"Count":[{"In":"Hand"},{"OwnedBy":{"Bound":"opp"}}]},"source":"This","to":{"Bound":"opp"}}}]"#,
        "Deals damage to that player equal to the number of cards in their hand"
    )]
    #[case::counters_moved(
        r#"[{"PutCounters":{"count":{"AnyCounters":{"Target":0}},"counter":"charge","on":{"Bound":"card"}}}]"#,
        "Put that many charge counters on it"
    )]
    #[case::life_by_the_cards_milled(
        r#"[{"Mill":{"as":"milled","count":{"Counters":{"counter":{"Other":"influence"},"on":"This"}}}},{"LoseLife":{"amount":{"Stat":{"of":{"Bound":"milled"},"stat":"ManaValue"}},"who":{"Target":0}}}]"#,
        "Mill a card for each influence counter on ~. That player loses life equal to the total mana value of those cards"
    )]
    #[case::the_pile_face_down(
        r#"[{"Move":{"to":"Graveyard","what":{"Bound":"down"}}},{"Choose":{"as":"kept","count":{"max":1,"min":0},"from":{"Each":[{"In":"Exile"},{"Is":{"Bound":"up"}},{"Not":{"Type":"Land"}}]}}},{"CastFromZone":{"free":true,"what":{"Bound":"kept"}}},{"Move":{"to":"Hand","what":{"Bound":"up"}}}]"#,
        "Put the face-down pile into the graveyard"
    )]
    #[case::a_counter_for_a_choice(
        r#"[{"If":{"condition":{"Matches":{"selector":[{"HasCounter":{"Other":"charge"}}],"subject":"This"}},"then":[{"RemoveCounters":{"counter":"charge","from":"This"}},{"Reflexive":{"effects":[{"Modal":{"modes":[{"effects":[{"DealDamage":{"amount":4,"source":"This","to":{"Target":0}}}],"targets":[{"what":"AnyTarget"}]},{"effects":[{"Continuous":{"affected":"This","duration":"UntilEndOfTurn","mods":[{"AddKeyword":"Lifelink"},{"AddKeyword":"Indestructible"}]}}]}]}}]}}]}}]"#,
        "Remove a charge counter from ~. When you do, choose: ~ deals 4 damage to the target, or ~ gains lifelink and indestructible until end of turn"
    )]
    #[case::untapped_by_the_type_chosen(
        r#"[{"Untap":{"what":{"Each":[{"ChosenAs":"type"},"Tapped",{"ControlledBy":{"Target":0}}]}}}]"#,
        "Untap all tapped permanents of the chosen type that player controls"
    )]
    #[case::a_keyword_with_a_number(
        r#"[{"Continuous":{"affected":"This","duration":"UntilYourNextUpkeep","mods":[{"AddKeyword":{"Macro":{"amount":3,"name":"rampage"}}}]}}]"#,
        "Gains rampage 3 until your next upkeep"
    )]
    #[case::at_end_of_combat(
        r#"[{"DelayedTrigger":{"effects":[{"Destroy":{"what":{"Bound":"c"}}}],"when":{"StepBegins":{"step":"EndCombat"}}}}]"#,
        "At end of combat, destroy it"
    )]
    #[case::a_card_taken_from_a_hand(
        r#"[{"Choose":{"as":"chosen","from":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}},{"Not":{"Type":"Land"}}]}}},{"Exile":{"duration":"WhileSourceOnBattlefield","what":{"Bound":"chosen"}}}]"#,
        "Exile a nonland card you choose from that player's hand until ~ leaves the battlefield"
    )]
    #[case::another_creature_for_a_turn(
        r#"[{"Continuous":{"affected":{"Target":0},"duration":"UntilEndOfTurn","mods":[{"SetPT":{"power":4,"toughness":4}},{"SetColors":["Blue"]},{"SetCreatureTypes":["Octopus"]},{"SetTypes":["Creature"]}]}}]"#,
        "Becomes a 4/4 blue Octopus creature until end of turn"
    )]
    #[case::life_by_what_died(
        r#"[{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"Subtype":"Dalek"}]}}},{"LoseLife":{"amount":{"TallyTotal":{"event":"Died","filter":[{"Subtype":"Dalek"}],"stat":"Power","who":"EachPlayer"}},"who":"Opponents"}}]"#,
        "Destroy all Dalek creatures. Each opponent loses life equal to the total power of those that died"
    )]
    #[case::an_odd_number(
        r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Test":{"left":{"Stat":{"of":"Candidate","stat":"ManaValue"}},"op":"Ne","right":{"Times":{"by":2,"of":{"Half":{"of":{"Stat":{"of":"Candidate","stat":"ManaValue"}},"up":false}}}}}}]},"duration":"UntilEndOfTurn","mods":["CantBlock"]}}]"#,
        "Each creature with odd mana value can't block this turn"
    )]
    #[case::stolen_for_the_attack(
        r#"[{"Choose":{"as":"stolen","from":{"Each":[{"Type":"Creature"},{"ControlledBy":"Defending"}]}}},{"Continuous":{"affected":{"Bound":"stolen"},"duration":"UntilEndOfTurn","mods":[{"SetController":"You"}]}},{"Tap":{"what":{"Bound":"stolen"}}},{"JoinAttack":{"against":"Defending","what":{"Bound":"stolen"}}}]"#,
        "Gain control of a creature defending player controls until end of turn. It's tapped and attacking"
    )]
    #[case::put_out_if_it_fits(
        r#"[{"Choose":{"as":"card","from":{"Each":[{"In":"Hand"},{"OwnedBy":"You"}]}}},{"Reveal":{"what":{"Bound":"card"}}},{"Move":{"to":{"Battlefield":{}},"what":{"Each":[{"In":"Hand"},{"Is":{"Bound":"card"}},{"Type":"Creature"}]}}}]"#,
        "Reveal a card from your hand and put it onto the battlefield if it's a creature card"
    )]
    #[case::a_card_put_back(
        r#"[{"Choose":{"as":"put","from":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]},"who":{"Target":0}}},{"Move":{"to":{"Library":{"place":"Top"}},"what":{"Bound":"put"}}}]"#,
        "That player puts a card from their hand on top of their library"
    )]
    #[case::turned_up(r#"[{"TurnFaceUp":{"what":"Dealer"}}]"#, "Turn that creature face up")]
    #[case::away_until_the_upkeep(
        r#"[{"Exile":{"as":"exiled","what":"This"}},{"DelayedTrigger":{"effects":[{"Move":{"to":{"Battlefield":{}},"what":{"Bound":"exiled"}}}],"when":{"StepBegins":{"step":"Upkeep","whose":"You"}}}},{"LoseLife":{"amount":2}}]"#,
        "Exile ~. At the beginning of your next upkeep, put it onto the battlefield. Lose 2 life"
    )]
    #[case::an_even_number(
        r#"[{"Move":{"to":"Hand","what":{"Each":[{"Type":"Creature"},{"Test":{"left":{"Stat":{"of":"Candidate","stat":"Power"}},"op":"Eq","right":{"Times":{"by":2,"of":{"Half":{"of":{"Stat":{"of":"Candidate","stat":"Power"}},"up":false}}}}}}]}}}]"#,
        "Return each creature with even power to its owner's hand"
    )]
    #[case::cards_put_below(
        r#"[{"Move":{"to":{"Library":{"order":"Chosen","place":"Bottom"}},"what":{"Bound":"top"}}},{"Move":{"to":"Hand","what":"This"}}]"#,
        "Put them on the bottom of your library in any order. Return ~ to its owner's hand"
    )]
    #[case::a_token_sized_by_counters(
        r#"[{"CreateToken":{"token":{"Sized":{"size":{"AnyCounters":"This"},"token":{"colors":["White"],"name":"Spirit","subtypes":["Spirit"],"types":["Creature"]}}}}}]"#,
        "Create an X/X Spirit token, where X is the number of counters on ~"
    )]
    #[case::a_creature_shuffled_away(
        r#"[{"Choose":{"as":"other","from":{"Each":[{"Type":"Creature"},{"OwnedBy":{"OwnerOf":{"Target":0}}}]},"who":{"OwnerOf":{"Target":0}}}},{"Move":{"to":{"Library":{"place":"Shuffled"}},"what":{"Bound":"other"}}}]"#,
        "Its owner shuffles a creature they own into their library"
    )]
    #[case::all_but_a_number(
        r#"[{"Sacrifice":{"count":{"Sum":[{"Count":[{"ControlledBy":{"Target":0}}]},{"Times":{"by":-1,"of":{"ChosenAs":"number"}}}]},"filter":[],"who":{"Target":0}}}]"#,
        "That player sacrifices all but that many permanents"
    )]
    #[case::exiled_until_found(
        r#"[{"ExileUntil":{"as":"found","exiled_as":"exiled","filter":[{"Not":{"Type":"Land"}}],"who":{"Bound":"opp"}}},{"CastFromZone":{"free":true,"what":{"Bound":"found"}}}]"#,
        "That player exiles cards from the top of their library until they exile a nonland card. You may cast it without paying its mana cost"
    )]
    #[case::the_second_pile(r#"[{"Reveal":{"what":{"Bound":"pile2"}}}]"#, "The second pile")]
    #[case::one_from_each(
        r#"[{"RepeatEach":{"as":"artifact","effects":[{"DealDamage":{"amount":1,"source":{"Bound":"artifact"},"to":{"Bound":"opponent"}}}],"over":{"Each":[{"Type":"Artifact"},{"Type":"Creature"},{"ControlledBy":"You"}]}}}]"#,
        "Each artifact creature you control deals 1 damage to that player"
    )]
    #[case::mana_for_each(
        r#"[{"AddMana":{"mana":{"Fixed":["Black","Black","Black"]},"times":"X","who":{"Target":0}}}]"#,
        "That player adds three black mana for each artifact sacrificed"
    )]
    #[case::a_card_sought(
        r#"[{"Seek":{"filter":[{"Compare":{"op":"Lt","stat":"ManaValue","to":{"Stat":{"of":{"Bound":"discarded"},"stat":"ManaValue"}}}}]}}]"#,
        "Seek a card with lesser mana value"
    )]
    #[case::both_put_out(
        r#"[{"Move":{"to":{"Battlefield":{}},"what":{"Union":[{"Bound":"creature"},{"Bound":"land"}]}}}]"#,
        "Put them onto the battlefield"
    )]
    #[case::bound_for_the_bottom(
        r#"[{"Bind":{"adds":true,"as":"bottoms","what":{"Bound":"creature"}}}]"#,
        "Put it on the bottom of its owner's library"
    )]
    fn an_option_says_what_it_does(#[case] effects: &str, #[case] said: &str) {
        let effects: Vec<Effect> = serde_json::from_str(effects).unwrap();
        assert_eq!(
            w2d_label(&effects, ""),
            ChoiceOption::Label(said.to_owned())
        );
    }

    #[rstest]
    #[case::two_unlike_effects(r#"[{"Draw":{}},{"Shuffle":{}}]"#)]
    #[case::mana_without_a_count(r#"[{"AddMana":{"mana":{"Fixed":["White"]}}}]"#)]
    #[case::nothing("[]")]
    fn an_effect_of_another_kind_has_no_words_here(#[case] effects: &str) {
        let effects: Vec<Effect> = serde_json::from_str(effects).unwrap();
        assert_eq!(label(&effects), None);
    }
}
