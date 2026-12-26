//! cl6: sentences about several cards or several players (checker only): a search for cards with different names, an
//! opponent who chooses some of the cards found, two piles of which an opponent chooses one, and each player who puts cards
//! of their own onto the battlefield. What is done with a creature type chosen first is in `rk4_chosen_type.rs`.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::super::super::amounts::count_word;
use super::w4d_parts::{clauses, heads, joined, parts, with_effects};
use crate::ability::{Ability, LoyaltyCost};

/// How a sentence goes on after the cards of a search.
const AFTER_CARDS: [&str; 3] = [", reveal them", " and reveal them", ", put them"];

/// Adds the wordings of an ability in one of the shapes; a loyalty ability is said as a spell after its cost.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if let Ability::Loyalty {
        cost,
        condition: None,
        targets,
        effects,
    } = ability
    {
        let cost = match cost {
            LoyaltyCost::Plus(number) => format!("+{number}"),
            LoyaltyCost::Minus(number) => format!("\u{2212}{number}"),
            _ => return,
        };
        let mut said = Vec::new();
        let spell = Ability::Spell {
            targets: targets.clone(),
            effects: effects.clone(),
        };
        add(&spell, &mut said);
        texts.extend(said.iter().map(|text| format!("{cost}: {text}")));
        return;
    }
    let effects = ability.effects();
    if effects.is_empty() || effects.len() > 8 {
        return;
    }
    let Some((value, steps)) = parts(ability) else {
        return;
    };
    texts.extend(cl6_different_names(&value, &steps));
    texts.extend(cl6_opponent_chooses(&value, &steps));
    texts.extend(cl6_pile_of_an_opponent(&value, &steps));
    texts.extend(cl6_any_number_each(&value, &steps));
    texts.extend(cl6_one_and_or_another(&value, &steps));
    if steps
        .iter()
        .any(|effect| step(effect, "RepeatEach").is_some())
    {
        let put: Vec<String> = texts.iter().flat_map(|text| cl6_put_from(text)).collect();
        texts.extend(put);
    }
}

/// What a step holds under its one key.
fn step<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    let map = value.as_object()?;
    (map.len() == 1).then(|| map.get(key)).flatten()
}

/// Whether the step moves the cards named `name` to `to` and says no more.
fn moves(effect: &Value, name: &Value, to: &Value) -> bool {
    step(effect, "Move") == Some(&json!({"what": {"Bound": name}, "to": to}))
}

/// The search without its demand of different names or powers, whether it is for up to X cards, which it then says as
/// two, and the words of the demand; `None` when it makes no demand or is for one card.
fn without_distinct(search: &Value) -> Option<(Value, bool, &'static str)> {
    let mut plain = step(search, "Search")?.clone();
    let fields = plain.as_object_mut()?;
    let demand = match (fields.remove("distinct"), fields.remove("differ")) {
        (Some(Value::Bool(true)), None) => "with different names",
        (None, Some(rule)) if rule == json!("DifferentPowers") => "with different powers",
        (None, Some(rule)) if rule == json!("DifferentManaValues") => "with different mana values",
        _ => return None,
    };
    let max = fields.get_mut("count")?.get_mut("max")?;
    let for_x = *max == json!("X");
    if for_x {
        *max = json!(2);
    }
    (max.as_u64()? > 1).then(|| (json!({"Search": plain}), for_x, demand))
}

/// The cards of a search with its demand ("with different names") said of them: "creature cards", "creature cards with mana value X".
fn named_apart(cards: &str, demand: &str) -> Option<String> {
    if cards.ends_with(" cards") {
        return Some(format!("{cards} {demand}"));
    }
    let (cards, value) = cards.cut_once(" cards with mana value ")?;
    Some(format!(
        "{cards} cards {demand} that each have mana value {value}"
    ))
}

/// "Search your library for up to two creature cards with different names, reveal them, ...": the search said without the
/// demand, which is then put on the cards.
fn cl6_different_names(value: &Value, steps: &[Value]) -> Vec<String> {
    let Some(at) = steps
        .iter()
        .position(|effect| without_distinct(effect).is_some())
    else {
        return Vec::new();
    };
    let others = steps
        .iter()
        .enumerate()
        .any(|(other, effect)| other != at && effect.to_string().contains("\"Search\""));
    let Some((plain, for_x, demand)) = without_distinct(&steps[at]).filter(|_| !others) else {
        return Vec::new();
    };
    let mut twin = steps.to_vec();
    twin[at] = plain;
    with_effects(value, &twin)
        .iter()
        .filter_map(|text| {
            let from = text.place_of("earch your library for up to ")?;
            let to = AFTER_CARDS
                .iter()
                .filter_map(|after| text[from..].find(after))
                .min()?
                + from;
            let cards = named_apart(&text[from..to], demand)?;
            let cards = if for_x {
                cards.swap_once(" up to two ", " up to X ")
            } else {
                cards
            };
            Some(format!("{}{cards}{}", &text[..from], &text[to..]))
        })
        .collect()
}

/// Where the cards an opponent did not choose go, as the sentence says it.
fn put_where(to: &Value) -> Option<&'static str> {
    let places = [
        (json!("Hand"), "into your hand"),
        (json!("Graveyard"), "into your graveyard"),
        (json!({"Battlefield": {}}), "onto the battlefield"),
        (
            json!({"Battlefield": {"tapped": true}}),
            "onto the battlefield tapped",
        ),
    ];
    places
        .into_iter()
        .find_map(|(place, said)| (place == *to).then_some(said))
}

/// "Search your library for up to four land cards with different names and reveal them. An opponent chooses two of those
/// cards. Put the chosen cards into your graveyard and the rest into your hand. Then shuffle."
fn cl6_opponent_chooses(value: &Value, steps: &[Value]) -> Vec<String> {
    let [search, choose, chosen_to, rest_to, after @ ..] = steps else {
        return Vec::new();
    };
    let said = || {
        let found = step(search, "Search")?;
        let found_as = found.get("as")?;
        if found.get("reveal") != Some(&json!(true)) || found.get("also").is_some() {
            return None;
        }
        let chosen = step(choose, "Choose")?;
        let count = chosen.get("count")?.get("min")?;
        let (chosen_as, rest_as) = (chosen.get("as")?, chosen.get("rest_as")?);
        if *choose
            != json!({"Choose": {"who": "Opponents", "from": {"Bound": found_as},
                "count": {"min": count, "max": count}, "as": chosen_as, "rest_as": rest_as}})
        {
            return None;
        }
        let number =
            count_word(u32::try_from(count.as_u64()?).ok()?).filter(|_| *count != json!(1))?;
        let kept = put_where(step(rest_to, "Move")?.get("to")?)?;
        if !moves(rest_to, rest_as, step(rest_to, "Move")?.get("to")?) {
            return None;
        }
        let shuffled = json!({"Library": {"place": "Shuffled"}});
        let moved = if after.is_empty() && moves(chosen_to, chosen_as, &shuffled) {
            vec![format!(
                "Shuffle the chosen cards into your library and put the rest {kept}."
            )]
        } else if after == [json!({"Shuffle": {}})] {
            let to = step(chosen_to, "Move")?.get("to")?;
            if !moves(chosen_to, chosen_as, to) {
                return None;
            }
            let put = format!(
                "Put the chosen cards {} and the rest {kept}",
                put_where(to)?
            );
            vec![
                format!("{put}. Then shuffle."),
                format!("{put}, then shuffle."),
            ]
        } else {
            return None;
        };
        // The search alone, worded with its cards put into the hand.
        let searched = [
            search.clone(),
            json!({"Move": {"what": {"Bound": found_as}, "to": "Hand"}}),
            json!({"Shuffle": {}}),
        ];
        Some(
            clauses(&searched)
                .iter()
                .filter_map(|text| {
                    text.strip_suffix(", reveal them, put them into your hand, then shuffle")
                })
                .flat_map(|cards| {
                    moved.iter().map(move |moved| {
                        format!(
                            "{cards} and reveal them. An opponent chooses {number} of those cards. {moved}"
                        )
                    })
                })
                .collect::<Vec<String>>(),
        )
    };
    after_heads(value, &said().unwrap_or_default())
}

/// The sentences after each head of the ability: nothing, its cost or its trigger.
fn after_heads(value: &Value, sentences: &[String]) -> Vec<String> {
    if sentences.is_empty() {
        return Vec::new();
    }
    heads(value)
        .iter()
        .flat_map(|head| sentences.iter().map(|sentence| joined(head, sentence)))
        .collect()
}

/// "Reveal the top five cards of your library and separate them into two piles. An opponent chooses one of those piles.
/// Put that pile into your hand and the other into your graveyard.": the controller makes the piles, an opponent chooses.
fn cl6_pile_of_an_opponent(value: &Value, steps: &[Value]) -> Vec<String> {
    let Some(at) = steps
        .iter()
        .position(|effect| step(effect, "SeparatePiles").is_some())
    else {
        return Vec::new();
    };
    let (before, piles, after) = (&steps[..at], &steps[at], &steps[at + 1..]);
    let said = || {
        let made = step(piles, "SeparatePiles")?;
        let (what, chosen, other) = (made.get("what")?, made.get("as")?, made.get("rest_as")?);
        if *made != json!({"what": what, "chooser": "Opponents", "as": chosen, "rest_as": other}) {
            return None;
        }
        let [to_hand, to_graveyard] = after else {
            return None;
        };
        if !moves(to_hand, chosen, &json!("Hand"))
            || !moves(to_graveyard, other, &json!("Graveyard"))
        {
            return None;
        }
        // The cards separated are the ones the steps before revealed or exiled, every one of them.
        let opens: Vec<String> = match before {
            [look, reveal] => {
                let top = step(look, "LookAtTop")?.get("as")?;
                if *what != json!({"Bound": top}) || *reveal != json!({"Reveal": {"what": what}}) {
                    return None;
                }
                let count = step(look, "LookAtTop")?.get("count")?;
                let count = match count.as_u64() {
                    Some(number) => count_word(u32::try_from(number).ok()?)?.to_owned(),
                    None if *count == json!("X") => "X".to_owned(),
                    None if *count == json!({"Sum": ["X", 1]}) => "X plus one".to_owned(),
                    None => return None,
                };
                vec![format!("Reveal the top {count} cards of your library")]
            }
            [exile] => {
                let exiled = step(exile, "Exile")?.get("as")?;
                if *what != json!({"Bound": exiled}) {
                    return None;
                }
                let plain = json!({"Exile": {"what": step(exile, "Exile")?.get("what")?}});
                with_effects(value, &[plain])
                    .iter()
                    .filter(|text| text.starts_with("Exile "))
                    .filter_map(|text| text.strip_suffix('.').map(str::to_owned))
                    .collect()
            }
            _ => return None,
        };
        Some(
            opens
                .iter()
                .map(|opens| {
                    format!(
                        "{opens} and separate them into two piles. An opponent chooses one of those piles. Put that pile into your hand and the other into your graveyard."
                    )
                })
                .collect::<Vec<String>>(),
        )
    };
    let said = said().unwrap_or_default();
    let targeted = value
        .get("Spell")
        .is_some_and(|spell| spell.get("targets").is_some());
    if targeted {
        return said;
    }
    after_heads(value, &said)
}

/// The step for each player with "up to one" for "any number": the choice is among all of the player's own cards of the
/// group in one zone, as many as there are.
fn one_for_any_number(effect: &Value) -> Option<Value> {
    let mut twin = effect.clone();
    let each = twin.get_mut("RepeatEach")?;
    let player = json!({"Bound": each.get("as")?});
    let [choose, _] = each.get_mut("effects")?.as_array_mut()?.as_mut_slice() else {
        return None;
    };
    let choose = choose.get_mut("Choose")?;
    if *choose.get("who")? != player {
        return None;
    }
    let from = choose.get("from")?.get("Each")?.as_array()?.clone();
    let count = choose.get_mut("count")?;
    let most = count.get("max")?.get("Count")?.as_array()?;
    let same = most.len() == from.len() && most.iter().all(|pred| from.contains(pred));
    if !same || *count.get("min")? != json!(0) || !from.contains(&json!({"OwnedBy": player})) {
        return None;
    }
    *count = json!({"min": 0, "max": 1});
    Some(twin)
}

/// "Each player may put any number of creature cards from their hand onto the battlefield."
fn cl6_any_number_each(value: &Value, steps: &[Value]) -> Vec<String> {
    let mut found = steps
        .iter()
        .enumerate()
        .filter_map(|(at, effect)| Some((at, one_for_any_number(effect)?)));
    let (Some((at, twin)), None) = (found.next(), found.next()) else {
        return Vec::new();
    };
    let mut plain = steps.to_vec();
    plain[at] = twin;
    with_effects(value, &plain)
        .iter()
        .filter_map(|text| {
            let from = text.place_of(" may put a")? + " may put ".len();
            let to = text[from..].place_of(" card from their hand onto the battlefield")? + from;
            let cards = text[from..to]
                .strip_prefix("an ")
                .or_else(|| text[from..to].strip_prefix("a "))?;
            (!cards.contains('.')).then(|| {
                format!(
                    "{}any number of {} cards{}",
                    &text[..from],
                    cards.swap_all(", or ", ", and/or "),
                    &text[to + " card".len()..]
                )
            })
        })
        .collect()
}

/// "Each player puts a creature card from their graveyard onto the battlefield" for "returns ... to the battlefield", and
/// "put an artifact or enchantment card onto the battlefield from their hand" for "from their hand onto the battlefield".
fn cl6_put_from(text: &str) -> Vec<String> {
    let mut said = Vec::new();
    for (verb, put) in [
        (" player returns a", " player puts a"),
        (" opponent returns a", " opponent puts a"),
    ] {
        if let Some((head, rest)) = text.split_once(verb)
            && let Some((cards, tail)) = rest.cut_once(" from their graveyard to the battlefield")
            && !cards.contains('.')
        {
            said.push(format!(
                "{head}{put}{cards} from their graveyard onto the battlefield{tail}"
            ));
        }
    }
    if let Some((head, rest)) = text.cut_once(" may put a")
        && let Some((cards, tail)) = rest.cut_once(" from their hand onto the battlefield")
        && !cards.contains('.')
    {
        said.push(format!(
            "{head} may put a{cards} onto the battlefield from their hand{tail}"
        ));
    }
    said
}

/// The tests of a choice of up to one card from one group, without the demand that it is not `taken` already.
fn up_to_one<'a>(choice: &'a Value, taken: Option<&Value>) -> Option<(Vec<&'a Value>, bool)> {
    let choice = step(choice, "Choose")?;
    let (name, from) = (choice.get("as")?, choice.get("from")?.get("Each")?);
    if *choice != json!({"from": {"Each": from}, "count": {"min": 0, "max": 1}, "as": name}) {
        return None;
    }
    let other = taken.map(|taken| json!({"Not": {"Is": {"Bound": taken}}}));
    let tests = from.as_array()?;
    let kept: Vec<&Value> = tests
        .iter()
        .filter(|test| Some(*test) != other.as_ref())
        .collect();
    let apart = kept.len() < tests.len();
    Some((kept, apart))
}

/// "You may put a creature card and/or a land card from among them into your hand.": two choices of up to one card, of one
/// group but for one test each, and both cards into the hand. The sentence is the one of the first choice alone with the
/// noun of the second choice alone beside its own.
fn cl6_one_and_or_another(value: &Value, steps: &[Value]) -> Vec<String> {
    let choices: Vec<usize> = (0..steps.len())
        .filter(|at| step(&steps[*at], "Choose").is_some())
        .collect();
    let [one, two] = choices.as_slice() else {
        return Vec::new();
    };
    let twins = || {
        let name = |at: usize| step(&steps[at], "Choose")?.get("as");
        let (first, second) = (name(*one)?, name(*two)?);
        let (from_one, _) = up_to_one(&steps[*one], None)?;
        let (from_two, apart) = up_to_one(&steps[*two], Some(first))?;
        let only = |these: &[&Value], those: &[&Value]| {
            these.iter().filter(|test| !those.contains(*test)).count() == 1
        };
        let to_hand = |name: &Value| {
            steps
                .iter()
                .position(|effect| moves(effect, name, &json!("Hand")))
        };
        let (put_one, put_two) = (to_hand(first)?, to_hand(second)?);
        // The second card is another one: the choice says so, or the first card is in the hand by then.
        if first == second
            || from_one.len() != from_two.len()
            || !only(&from_one, &from_two)
            || !only(&from_two, &from_one)
            || !(apart || put_one < *two)
            || put_one < *one
            || put_two < *two
        {
            return None;
        }
        let without = |gone: [usize; 2], plain: Option<Value>| {
            steps
                .iter()
                .enumerate()
                .filter(|(at, _)| !gone.contains(at))
                .map(|(at, effect)| match &plain {
                    Some(plain) if at == *two => plain.clone(),
                    _ => effect.clone(),
                })
                .collect::<Vec<Value>>()
        };
        let alone = json!({"Choose": {"from": {"Each": from_two},
            "count": {"min": 0, "max": 1}, "as": second}});
        Some((
            without([*two, put_two], None),
            without([*one, put_one], Some(alone)),
        ))
    };
    let Some((first, second)) = twins() else {
        return Vec::new();
    };
    let cut = |text: &str| {
        let (head, rest) = text.cut_once(" may put ")?;
        let (card, tail) = rest.cut_once(" from among ")?;
        (card.starts_with('a') && !card.contains('.'))
            .then(|| (head.to_owned(), card.to_owned(), tail.to_owned()))
    };
    let others: Vec<(String, String, String)> = with_effects(value, &second)
        .iter()
        .filter_map(|text| cut(text))
        .collect();
    with_effects(value, &first)
        .iter()
        .filter_map(|text| cut(text))
        .flat_map(|(head, card, tail)| {
            others
                .iter()
                .filter(|other| other.0 == head && other.2 == tail)
                .map(|other| format!("{head} may put {card} and/or {} from among {tail}", other.1))
                .collect::<Vec<String>>()
        })
        .collect()
}
