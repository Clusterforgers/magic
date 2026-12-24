//! clread9: conditions no other writer words, in every place a condition is written (checker only): cards drawn,
//! permanents sacrificed or an opponent's spells this turn, no card of a type in your hand, the total power or toughness
//! of creatures you control, creatures that share a creature type, the total power you attacked with, the player who did
//! not start, and what you cast from your hand. Each makes way for a condition on your life that no card prints, whose words then make way for its own.

use serde_json::{Value, json};

use super::w4d_parts::wordings;
use crate::compile::read::amounts::count_word;

/// The life total of the first stand-in, which no card prints; each further one has the next number.
const STAND_IN: u64 = 777;

/// The most conditions worded in one ability.
const MOST: usize = 3;

/// The wordings of an ability with one to three of these conditions.
pub(super) fn worded(value: &Value) -> Vec<String> {
    let mut plain = value.clone();
    let mut facts = Vec::new();
    not_the_starting_player(&mut plain, &mut facts);
    let attacks = value.pointer("/Triggered/when/Attacks").is_some();
    swap(&mut plain, attacks, &mut facts);
    if facts.is_empty() || facts.len() > MOST {
        return Vec::new();
    }
    let mut texts = wordings(&plain);
    for (number, said) in (STAND_IN..).zip(&facts) {
        let marks = [
            format!("you have {number} or less life"),
            format!("your life total is {number} or less"),
        ];
        texts = texts
            .iter()
            .flat_map(|text| {
                let mark = marks.iter().find(|mark| text.matches(*mark).count() == 1);
                said.iter()
                    .filter_map(move |fact| Some(text.replacen(mark?.as_str(), fact, 1)))
            })
            .collect();
    }
    texts.sort();
    texts.dedup();
    texts
}

/// The condition that stands in for the fact at `at`.
fn stand_in(at: usize) -> Value {
    let number = (STAND_IN..).nth(at).unwrap_or(STAND_IN);
    json!({"Compare": {"left": {"Life": "You"}, "op": "Le", "right": number}})
}

/// "This spell costs {1} less to cast if you weren't the starting player.": printed as a discount under a condition, kept
/// as a number that is one or none.
fn not_the_starting_player(plain: &mut Value, facts: &mut Vec<Vec<String>>) {
    let Some(cost) = plain.get_mut("CostModifier").and_then(Value::as_object_mut) else {
        return;
    };
    let once = json!({"When": {"condition": {"StartingPlayer": "You"}, "then": 0, "otherwise": 1}});
    if cost.get("per") != Some(&once) || cost.contains_key("condition") {
        return;
    }
    cost.remove("per");
    cost.insert("condition".to_owned(), stand_in(facts.len()));
    facts.push(vec!["you weren't the starting player".to_owned()]);
}

/// Swaps every condition with words of its own for its stand-in, in the order of the JSON.
fn swap(value: &mut Value, attacks: bool, facts: &mut Vec<Vec<String>>) {
    match value {
        Value::Array(all) => all.iter_mut().for_each(|each| swap(each, attacks, facts)),
        Value::Object(map) => {
            for (key, each) in map.iter_mut() {
                if key == "condition" || key == "if" {
                    let mut said = fact(each);
                    if key == "if" && attacks {
                        said.extend(attacked_with(each));
                    }
                    if !said.is_empty() {
                        *each = stand_in(facts.len());
                        facts.push(said);
                        continue;
                    }
                }
                swap(each, attacks, facts);
            }
        }
        _ => {}
    }
}

/// Whether the list holds these predicates and no other, in any order.
fn holds(list: &Value, wanted: &[Value]) -> bool {
    list.as_array()
        .is_some_and(|all| all.len() == wanted.len() && wanted.iter().all(|w| all.contains(w)))
}

/// The creatures you control, as a selector names them.
fn your_creatures() -> [Value; 2] {
    [json!({"Type": "Creature"}), json!({"ControlledBy": "You"})]
}

/// "two or more cards", "a permanent": at least `least` of the noun.
fn at_least(least: u64, one: &str, many: &str) -> Option<String> {
    if least == 1 {
        return Some(one.to_owned());
    }
    let word = count_word(u32::try_from(least).ok()?)?;
    Some(format!("{word} or more {many}"))
}

/// The words of a condition after "if"; empty when it is none of these.
fn fact(condition: &Value) -> Vec<String> {
    if cast_from_your_hand(condition) {
        return vec!["you cast it from your hand".to_owned()];
    }
    let Some(compare) = condition.get("Compare") else {
        return Vec::new();
    };
    let (Some(left), Some(op), Some(right)) = (
        compare.get("left"),
        compare.get("op").and_then(Value::as_str),
        compare.get("right").and_then(Value::as_u64),
    ) else {
        return Vec::new();
    };
    let found = match op {
        "Ge" => this_turn(left, right)
            .or_else(|| opponents_spells(left, right))
            .or_else(|| together(left, right)),
        "Eq" if right == 0 => none_in_hand(left),
        _ => None,
    };
    found.unwrap_or_default()
}

/// Whether the condition is that you cast this from your hand; a card of your hand is your own.
fn cast_from_your_hand(condition: &Value) -> bool {
    let cast = json!({"WasCast": {"by": "You", "from": "Hand"}});
    let known = [&cast, &json!("This"), &json!({"OwnedBy": "You"})];
    let Some(matches) = condition.get("Matches") else {
        return false;
    };
    matches.get("subject") == Some(&json!("This"))
        && matches
            .get("selector")
            .and_then(Value::as_array)
            .is_some_and(|all| all.contains(&cast) && all.iter().all(|p| known.contains(&p)))
}

/// "you've drawn two or more cards this turn", "you sacrificed a permanent this turn".
fn this_turn(left: &Value, least: u64) -> Option<Vec<String>> {
    let tallied = left.get("Tallied")?;
    let (who, what) = (
        tallied.get("who")?.as_str()?,
        tallied.get("what")?.as_str()?,
    );
    let (verb, count) = match what {
        "Drawn" => ("drawn", at_least(least, "a card", "cards")?),
        "Sacrificed" => ("sacrificed", at_least(least, "a permanent", "permanents")?),
        _ => return None,
    };
    Some(match who {
        "You" if what == "Sacrificed" => vec![
            format!("you've sacrificed {count} this turn"),
            format!("you sacrificed {count} this turn"),
        ],
        "You" => vec![
            format!("you've {verb} {count} this turn"),
            format!("you drew {count} this turn"),
        ],
        "Opponents" if what == "Drawn" => vec![
            format!("an opponent has drawn {count} this turn"),
            format!("an opponent drew {count} this turn"),
        ],
        "Opponents" => vec![format!("an opponent has {verb} {count} this turn")],
        _ => return None,
    })
}

/// "an opponent cast two or more spells this turn": one of them alone did.
fn opponents_spells(left: &Value, least: u64) -> Option<Vec<String>> {
    let cast = json!({"Tallied": {"who": "Opponents", "what": "SpellsCast"}});
    let spells = if *left == cast {
        least
    } else {
        let of = left.pointer("/Players/PlayersWhere")?;
        let test = of.pointer("/test/Compare")?;
        let yours = json!({"Tallied": {"who": "You", "what": "SpellsCast"}});
        if least != 1
            || of.get("who") != Some(&json!("Opponents"))
            || test.get("left") != Some(&yours)
            || test.get("op") != Some(&json!("Ge"))
        {
            return None;
        }
        test.get("right")?.as_u64()?
    };
    let spells = at_least(spells, "a spell", "spells")?;
    Some(vec![
        format!("an opponent cast {spells} this turn"),
        format!("an opponent has cast {spells} this turn"),
    ])
}

/// "creatures you control have total power 8 or greater", "you control at least two creatures that share a creature type".
fn together(left: &Value, least: u64) -> Option<Vec<String>> {
    if let Some(total) = left.get("Total") {
        let stat = match total.get("stat")?.as_str()? {
            "Power" => "power",
            "Toughness" => "toughness",
            _ => return None,
        };
        return holds(total.get("of")?, &your_creatures()).then(|| {
            vec![format!(
                "creatures you control have total {stat} {least} or greater"
            )]
        });
    }
    let common = left.get("MostCommon")?;
    if least < 2
        || common.get("stat") != Some(&json!("CreatureType"))
        || !holds(common.get("of")?, &your_creatures())
    {
        return None;
    }
    let word = count_word(u32::try_from(least).ok()?)?;
    let share = "creatures that share a creature type";
    Some(vec![
        format!("you control {word} or more {share}"),
        format!("you control at least {word} {share}"),
    ])
}

/// "there are no land cards in your hand".
fn none_in_hand(left: &Value) -> Option<Vec<String>> {
    let cards = left.get("Count")?;
    let kind = cards
        .as_array()?
        .iter()
        .find_map(|pred| pred.get("Type")?.as_str())?;
    let wanted = [
        json!({"Type": kind}),
        json!({"OwnedBy": "You"}),
        json!({"In": "Hand"}),
    ];
    holds(cards, &wanted).then(|| {
        let kind = kind.to_lowercase();
        vec![format!("there are no {kind} cards in your hand")]
    })
}

/// "you attacked with creatures with total power 6 or greater this combat" (pack tactics), of an attack trigger.
fn attacked_with(condition: &Value) -> Option<String> {
    let compare = condition.pointer("/AtTrigger/Compare")?;
    let total = compare.pointer("/left/Total")?;
    let creatures = json!({"Type": "Creature"});
    let attacking = total.get("of")?;
    let yours = holds(attacking, &[creatures.clone(), json!("Attacking")])
        || holds(
            attacking,
            &[
                creatures,
                json!("Attacking"),
                json!({"ControlledBy": "You"}),
            ],
        );
    if !yours
        || total.get("stat") != Some(&json!("Power"))
        || compare.get("op") != Some(&json!("Ge"))
    {
        return None;
    }
    let least = compare.get("right")?.as_u64()?;
    Some(format!(
        "you attacked with creatures with total power {least} or greater this combat"
    ))
}
