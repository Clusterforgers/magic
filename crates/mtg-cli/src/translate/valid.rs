//! Forge's object and player descriptions in our DSL: valid-strings (`Creature.YouCtrl+Other`) as selectors, `Defined$`
//! words as references, and `ValidTgts$` as target specifications.

use serde_json::{Value, json};

use super::amount::amount;
use super::ctx::{CARD_TYPES, Ctx, SUPERTYPES, Tr, unmapped};
use super::keyword::keyword_name;
use crate::forge::script::Params;

const COLORS: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// A comparison operator word (`GE`) as the DSL names it.
pub fn cmp(word: &str) -> Option<&'static str> {
    Some(match word {
        "GE" => "Ge",
        "LE" => "Le",
        "EQ" => "Eq",
        "GT" => "Gt",
        "LT" => "Lt",
        "NE" => "Ne",
        _ => return None,
    })
}

/// `RememberedPlayerCtrl`: controlled by the remembered player. Cards a step moved are no player: asking whose they were
/// needs their controller as they left, so that stays a gap.
fn remembered_player_controls(ctx: &Ctx) -> Tr<Vec<Value>> {
    match super::memory::slot_ref(ctx, super::memory::Slot::Remembered) {
        Some(held)
            if held
                .get("Bound")
                .and_then(Value::as_str)
                .is_some_and(|name| ctx.counted.contains(name)) =>
        {
            unmapped("valid:RememberedPlayerCtrl-of-moved-cards")
        }
        Some(who) => Ok(vec![json!({"ControlledBy": who})]),
        None => unmapped("valid:RememberedPlayerCtrl-without-a-player"),
    }
}

/// `RememberedPlayerOwn`: owned by the remembered player, which must be a player: the one of a pass over players, or a
/// word that names players.
fn remembered_player_owns(ctx: &Ctx) -> Tr<Vec<Value>> {
    let held = super::memory::slot_ref(ctx, super::memory::Slot::Remembered);
    let pass = |held: &Value| {
        ctx.player_loop
            .as_ref()
            .is_some_and(|name| held == &json!({ "Bound": name }))
    };
    match held {
        Some(who) if pass(&who) || super::valid_atoms::is_player(&who) => {
            Ok(vec![json!({"OwnedBy": who})])
        }
        _ => unmapped("valid:RememberedPlayerOwn"),
    }
}

/// Whether the property is a word for the one object of a trigger's event.
fn triggered_object(prop: &str) -> bool {
    matches!(
        prop,
        "TriggeredAttacker"
            | "TriggeredAttackerLKICopy"
            | "TriggeredCard"
            | "TriggeredCardLKICopy"
            | "TriggeredSource"
            | "TriggeredSourceLKICopy"
    )
}

/// The predicates a property of a valid-string stands for.
pub(super) fn property(ctx: &Ctx, prop: &str) -> Tr<Vec<Value>> {
    let one = |value: Value| Ok(vec![value]);
    match prop {
        // Teams do not exist at our tables: a player's team is the player.
        "YouCtrl" => return one(json!({"ControlledBy": "You"})),
        "YourTeamCtrl" => return one(json!({"ControlledBy": "YourTeam"})),
        "OppCtrl" => return one(json!({"ControlledBy": "Opponents"})),
        "YouDontCtrl" => return one(json!({"Not": {"ControlledBy": "You"}})),
        "YouOwn" => return one(json!({"OwnedBy": "You"})),
        "OppOwn" => return one(json!({"OwnedBy": "Opponents"})),
        "Other" | "StrictlyOther" => return one(json!("Other")),
        "NotDefinedOriginalHost" if ctx.granted => return one(json!({"Not": {"Is": "Granter"}})),
        "Self" | "StrictlySelf" => return one(json!("This")),
        "EffectSource" if ctx.effect_source => return one(json!("This")),
        "tapped" | "Tapped" => return one(json!("Tapped")),
        "untapped" | "Untapped" => return one(json!("Untapped")),
        "attacking" => return one(json!("Attacking")),
        "blocking" => return one(json!("Blocking")),
        "token" | "Token" => return one(json!("Token")),
        "nonToken" => return one(json!({"Not": "Token"})),
        "Colorless" => return one(json!("Colorless")),
        "MultiColor" => return one(json!({"Compare": {"stat": "Colors", "op": "Ge", "to": 2}})),
        "EnchantedBy" | "EquippedBy" | "AttachedBy" => return one(json!({"Is": "Attached"})),
        "IsCommander" => return one(json!("Commander")),
        // The creature whose attack triggered the ability, the card or the source of its event.
        _ if ctx.trigger.is_some() && triggered_object(prop) => {
            let object = super::triggered::resolve(ctx.trigger.as_ref(), prop)?;
            return one(json!({"Is": object}));
        }
        // Attached to the object the line is about: its source.
        "Attached" => return one(json!({"AttachedTo": "This"})),
        // A permanent card outside the battlefield; on the battlefield every object is one.
        "Permanent" => {
            return one(json!({"AnyOf": PERMANENT_TYPES.map(|name| json!({"Type": name}))}));
        }
        "modified" => return one(json!("Modified")),
        "singleTarget" => return one(json!("SingleTarget")),
        "IsGoaded" | "Goaded" => return one(json!("Goaded")),
        "HasCounters" => return one(json!("HasAnyCounter")),
        "hasXCost" => return one(json!("XInCost")),
        "RememberedPlayerOwn" => return remembered_player_owns(ctx),
        "RememberedPlayerCtrl" => {
            return remembered_player_controls(ctx);
        }
        "ChosenCard" => {
            return match &ctx.chosen_card {
                Some(name) => one(json!({"Is": {"Bound": name}})),
                None => unmapped("valid:ChosenCard-without-a-choice"),
            };
        }
        "ChosenColor" | "ChosenType" => {
            return match &ctx.chosen {
                Some(name) => one(json!({"ChosenAs": name})),
                None => super::memory::entered_with(ctx, prop).map(|pred| vec![pred]),
            };
        }
        "ExiledWithSource" | "ExiledWithEffectSource" => return one(json!({"ExiledWith": "This"})),
        "enchanted" => return one(json!({"HasAttached": [{"Subtype": "Aura"}]})),
        "equipped" => return one(json!({"HasAttached": [{"Subtype": "Equipment"}]})),
        "Historic" => {
            return one(json!({"AnyOf": [
                {"Type": "Artifact"}, {"Supertype": "Legendary"}, {"Subtype": "Saga"}]}));
        }
        _ => {}
    }
    if let Some(preds) = super::valid_atoms::argument(ctx, prop)? {
        return Ok(preds);
    }
    if let Some(preds) = super::valid_more::property(ctx, prop)? {
        return Ok(preds);
    }
    if let Some(preds) = super::valid_atoms::suffixed(ctx, prop) {
        return Ok(preds);
    }
    if let Some(preds) = super::valid_atoms::atom(prop) {
        return Ok(preds);
    }
    if let Some(preds) = typed_property(prop) {
        return Ok(preds);
    }
    if let Some(preds) = numeric_property(ctx, prop)? {
        return Ok(preds);
    }
    if let Some(word) = prop.strip_prefix("with")
        && let Some(keyword) = keyword_name(&spaced(word))
    {
        return one(json!({"HasKeyword": keyword}));
    }
    if let Some(word) = prop.strip_prefix("without")
        && let Some(keyword) = keyword_name(&spaced(word))
    {
        return one(json!({"Not": {"HasKeyword": keyword}}));
    }
    if let Some(pred) = keyword_named(prop) {
        return one(pred);
    }
    if let Some(rest) = prop.strip_prefix("non")
        && ctx.world.subtypes.contains(&capitalize(rest))
    {
        return one(json!({"Not": {"Subtype": capitalize(rest)}}));
    }
    if prop.chars().next().is_some_and(char::is_uppercase) && ctx.world.subtypes.contains(prop) {
        return one(json!({"Subtype": prop}));
    }
    super::valid_grammar::rest(ctx, prop)
}

/// A keyword with a parameter (`withToxic`, `withoutForetell`): has it, or lacks it, at any value.
fn keyword_named(prop: &str) -> Option<Value> {
    let named = |word: &str| {
        mtg_cards::keyword::Keyword::NAMES
            .iter()
            .find(|name| name.eq_ignore_ascii_case(&spaced(word)))
    };
    if let Some(name) = prop.strip_prefix("without").and_then(named) {
        return Some(json!({"Not": {"HasKeywordNamed": name}}));
    }
    let name = prop.strip_prefix("with").and_then(named)?;
    Some(json!({ "HasKeywordNamed": name }))
}

/// `FirstStrike` as `First Strike`.
pub(super) fn spaced(word: &str) -> String {
    let mut out = String::new();
    for (at, c) in word.chars().enumerate() {
        if at > 0 && c.is_uppercase() && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// A card type, supertype or colour, or its negation (`nonLand`).
fn typed_property(prop: &str) -> Option<Vec<Value>> {
    let (negated, word) = match prop.strip_prefix("non") {
        Some(rest) => (true, capitalize(rest)),
        None => (false, prop.to_owned()),
    };
    let pred = if CARD_TYPES.contains(&word.as_str()) {
        json!({"Type": word})
    } else if SUPERTYPES.contains(&word.as_str()) {
        json!({"Supertype": word})
    } else if COLORS.contains(&word.as_str()) {
        json!({"Color": word})
    } else {
        return None;
    };
    Some(vec![if negated { json!({"Not": pred}) } else { pred }])
}

pub(super) fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `powerGE4`, `toughnessLE2`, `cmcEQ3`.
fn numeric_property(ctx: &Ctx, prop: &str) -> Tr<Option<Vec<Value>>> {
    // `Spell.ManaSpent GE4`: the mana spent to cast the spell against a number. A named bound (`LTX`) is read against the
    // card in some scripts and the spell in others, so only a number is read.
    if let Some(rest) = prop.strip_prefix("ManaSpent ")
        && let Some((op, bound)) = rest.get(..2).and_then(cmp).zip(rest.get(2..))
        && let Ok(bound) = bound.parse::<u32>()
    {
        return Ok(Some(vec![
            json!({"Compare": {"stat": "ManaSpent", "op": op, "to": bound}}),
        ]));
    }
    // `totalPT_LE5`: its power and toughness added together ("with total power and toughness 5 or less").
    if let Some(rest) = prop.strip_prefix("totalPT_")
        && let Some((op, bound)) = rest.get(..2).and_then(cmp).zip(rest.get(2..))
        && !bound.is_empty()
        && bound.chars().all(|c| c.is_ascii_alphanumeric())
    {
        let stat = |kind: &str| json!({"Stat": {"of": "Candidate", "stat": kind}});
        let total = json!({"Sum": [stat("Power"), stat("Toughness")]});
        return Ok(Some(vec![
            json!({"Test": {"left": total, "op": op, "right": amount(ctx, bound)?}}),
        ]));
    }
    let Some((stat, rest)) = [
        ("power", "Power"),
        ("toughness", "Toughness"),
        ("cmc", "ManaValue"),
    ]
    .iter()
    .find_map(|(word, stat)| prop.strip_prefix(word).map(|rest| (*stat, rest))) else {
        return Ok(None);
    };
    let Some((op, bound)) = rest.get(..2).and_then(cmp).zip(rest.get(2..)) else {
        return Ok(None);
    };
    let named = bound
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    if !named || !bound.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Ok(None);
    }
    // The bound is a number or the part that names it (`cmcLEX` reads the part `X`).
    let to = amount(ctx, bound)?;
    Ok(Some(vec![
        json!({"Compare": {"stat": stat, "op": op, "to": to}}),
    ]))
}

/// The predicates of the base word of an alternative (`Creature`, `Permanent`, `Elf`).
fn base(ctx: &Ctx, word: &str) -> Tr<Vec<Value>> {
    if CARD_TYPES.contains(&word) {
        return Ok(vec![json!({"Type": word})]);
    }
    match word {
        "Permanent" | "Card" | "card" | "Any" => Ok(Vec::new()),
        "Spell" => Ok(vec![json!("Spell")]),
        "Self" => Ok(vec![json!("This")]),
        // A word for a group of types reads as the property of the same name (`Affinity:Historic`).
        "Historic" | "Outlaw" | "Party" => property(ctx, word),
        _ if ctx.world.subtypes.contains(word) => Ok(vec![json!({"Subtype": word})]),
        _ => super::filter::base(word).map_or_else(|| unmapped(format!("valid-base:{word}")), Ok),
    }
}

/// The negation of the predicates of one property (`!token`); several predicates are negated by De Morgan: some of them fails.
fn negated(preds: Vec<Value>) -> Tr<Value> {
    // `!CastSaSource`: not the source itself is `Other`.
    if preds == [json!({"Not": "Other"})] {
        return Ok(json!("Other"));
    }
    let mut fails: Vec<Value> = preds
        .into_iter()
        .map(|pred| json!({ "Not": pred }))
        .collect();
    match fails.len() {
        0 => unmapped("valid:negation-of-nothing"),
        1 => Ok(fails.remove(0)),
        _ => Ok(json!({ "AnyOf": fails })),
    }
}

/// The properties of an alternative, split at `+`. A property with an object argument (`AttachedTo Creature.attacking`)
/// takes the `+` parts after it: they belong to the object it names (`AttachedTo Creature.attacking+OppCtrl` is an Aura
/// on an attacking creature an opponent controls). A name ends the argument: it names the object of the alternative
/// (`Equipment.AttachedTo Creature.YouCtrl+namedGroom's Finery` is an Equipment named Groom's Finery attached to a creature
/// you control).
pub(super) fn split_properties(props: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut greedy = false;
    for part in props.split('+').filter(|part| !part.is_empty()) {
        if part.starts_with("named") {
            greedy = false;
        }
        match out.last_mut() {
            Some(last) if greedy => {
                last.push('+');
                last.push_str(part);
            }
            _ => {
                greedy = [
                    "AttachedTo ",
                    "EnchantedBy ",
                    "EquippedBy ",
                    "SharesColorWith ",
                ]
                .iter()
                .any(|head| part.strip_prefix(head).is_some_and(|arg| arg.contains('.')));
                out.push(part.to_owned());
            }
        }
    }
    out
}

/// One alternative (`Creature.YouCtrl+Other`) as a selector.
pub fn selector(ctx: &Ctx, spec: &str) -> Tr<Vec<Value>> {
    let spec = spec.trim();
    let (head, props) = spec.split_once('.').unwrap_or((spec, ""));
    // A player is no object: the property names what the engine lacks.
    if head == "Player" && !props.is_empty() {
        return unmapped(format!("valid:Player.{props}"));
    }
    // Every unknown word of the alternative is reported, not only the first.
    let mut gaps = super::filter::Unknowns::default();
    let (mut preds, props) = if matches!(head, "Targeted" | "TargetedCard") {
        targeted_base(&objects(ctx.last_target()?)?, props)
    } else if head == "Triggered" && ctx.trigger.is_some() {
        // `Triggered.sameName`: the trigger's object, as `Targeted.sameName` is the target's.
        let object = super::triggered::resolve(ctx.trigger.as_ref(), "TriggeredCard")?;
        targeted_base(&objects(object)?, props)
    } else if let Some(slot) = memory_head(head) {
        targeted_base(&objects(super::memory::held_objects(ctx, slot)?)?, props)
    } else {
        (gaps.take(base(ctx, head)), split_properties(props))
    };
    let kind = preds.clone();
    for prop in props {
        let prop = prop.as_str();
        match super::valid_atoms::extreme(ctx, prop, &kind) {
            Ok(Some(found)) => {
                preds.extend(found);
                continue;
            }
            Ok(None) => {}
            Err(gap) => {
                gaps.note(&gap);
                continue;
            }
        }
        match prop.strip_prefix('!') {
            Some(inner) => match property(ctx, inner).and_then(negated) {
                Ok(pred) => preds.push(pred),
                Err(gap) => gaps.note(&gap),
            },
            None => preds.extend(gaps.take(property(ctx, prop))),
        }
    }
    gaps.finish()?;
    // `Targeted.sameName` names no type: the Oracle text's "each other creature with the same name" does.
    let shares_name = preds.iter().any(|pred| pred.get("SharesName").is_some());
    if shares_name
        && !preds.iter().any(|pred| pred.get("Type").is_some())
        && super::any_player::same_name_creatures(ctx.oracle)
    {
        preds.push(json!({"Type": "Creature"}));
    }
    // "Pirates" and "Elves" name the creatures of the type, "Pirate creatures" says it: the type word is left out beside a
    // creature type unless Forge's rendering of the text has it.
    let says_creature = |name: &str| ctx.oracle.contains(&format!("{name} creature"));
    let creature_type = preds.iter().any(|pred| {
        pred.get("Subtype")
            .and_then(Value::as_str)
            .is_some_and(|name| !NOT_CREATURE_TYPES.contains(&name) && !says_creature(name))
    });
    if creature_type {
        preds.retain(|pred| *pred != json!({"Type": "Creature"}));
    }
    ep31_type_before_creature(ctx, &mut preds);
    Ok(preds)
}

/// `Creature.Other+Enchantment` where the card says "other enchantment creatures": the printed type line puts the other
/// card type before "creature", so the predicates take that order too.
fn ep31_type_before_creature(ctx: &Ctx, preds: &mut Vec<Value>) {
    let creature = json!({"Type": "Creature"});
    let Some(at) = preds.iter().position(|pred| *pred == creature) else {
        return;
    };
    for ty in ["Artifact", "Enchantment"] {
        let printed = format!("{} creature", ty.to_lowercase());
        let pred = json!({ "Type": ty });
        if let Some(later) = preds.iter().skip(at + 1).position(|p| *p == pred)
            && ctx.oracle.to_lowercase().contains(&printed)
        {
            let moved = preds.remove(at + 1 + later);
            preds.insert(at, moved);
            return;
        }
    }
}

/// The card types a permanent can have.
const PERMANENT_TYPES: [&str; 6] = [
    "Artifact",
    "Battle",
    "Creature",
    "Enchantment",
    "Land",
    "Planeswalker",
];

/// Subtypes that are not creature types.
const NOT_CREATURE_TYPES: [&str; 22] = [
    "Aura",
    "Equipment",
    "Vehicle",
    "Fortification",
    "Saga",
    "Class",
    "Curse",
    "Shrine",
    "Treasure",
    "Food",
    "Clue",
    "Blood",
    "Gate",
    "Cave",
    "Desert",
    "Forest",
    "Island",
    "Mountain",
    "Plains",
    "Swamp",
    "Lesson",
    "Trap",
];

/// A cost selector writes its alternatives with `;` (`Creature.Other;Artifact`), each with its own properties; a name keeps
/// its `;` (it stands for a comma).
fn commas(spec: &str) -> String {
    if spec.contains("named") {
        spec.to_owned()
    } else {
        spec.replace(';', ",")
    }
}

/// `ValidSource$` as a selector. Forge writes "a source" as `Card.YouCtrl,Emblem.YouCtrl` because an emblem is not a card;
/// the selector of a source already takes any object, so an emblem alternative that a card alternative with the same
/// properties covers (`Other` aside: an emblem is never the object itself) is dropped.
pub fn source_any(ctx: &Ctx, spec: &str) -> Tr<Vec<Value>> {
    let spec = commas(spec);
    let alternatives: Vec<&str> = spec.split(',').map(str::trim).collect();
    let props = |alternative: &str, base: &str| -> Option<Vec<String>> {
        let rest = alternative.strip_prefix(base)?;
        if !rest.is_empty() && !rest.starts_with('.') {
            return None;
        }
        let mut props: Vec<String> = rest
            .split('+')
            .map(|part| part.trim_start_matches('.').to_owned())
            .filter(|part| !part.is_empty() && part != "Other")
            .collect();
        props.sort();
        Some(props)
    };
    let kept: Vec<&str> = alternatives
        .iter()
        .copied()
        .filter(|alternative| {
            props(alternative, "Emblem").is_none_or(|emblem| {
                !alternatives
                    .iter()
                    .any(|other| props(other, "Card").as_ref() == Some(&emblem))
            })
        })
        .collect();
    let before = ctx.scope.replace(super::filter::Scope::Source);
    let found = selector_any(ctx, &kept.join(","));
    ctx.scope.set(before);
    found
}

/// A comma-separated list of alternatives as a selector: one alternative, or alternatives that share their predicates but
/// one each (`Instant.YouCtrl,Sorcery.YouCtrl`, `Creature.attacking,Creature.blocking`).
pub fn selector_any(ctx: &Ctx, spec: &str) -> Tr<Vec<Value>> {
    let spec = &commas(spec);
    let alternatives = super::filter::alternatives(spec);
    if let [only] = alternatives.as_slice() {
        return selector(ctx, only);
    }
    if let Err(gap) = super::filter::parse(spec) {
        return unmapped(gap);
    }
    let mut gaps = super::filter::Unknowns::default();
    let mut lists: Vec<Vec<Value>> = Vec::new();
    for alternative in &alternatives {
        match selector(ctx, alternative) {
            Ok(list) => lists.push(list),
            Err(gap) => gaps.note(&gap),
        }
    }
    gaps.finish()?;
    let common: Vec<Value> = lists[0]
        .iter()
        .filter(|pred| lists.iter().all(|list| list.contains(pred)))
        .cloned()
        .collect();
    let mut different = Vec::new();
    // An alternative with no zone beside alternatives that name another zone (`TgtZone$ Stack,Battlefield`) is the table.
    let zoned = lists.iter().any(|list| {
        list.iter()
            .any(|pred| pred.get("In").is_some() && !common.contains(pred))
    });
    for list in &lists {
        let rest: Vec<&Value> = list.iter().filter(|pred| !common.contains(pred)).collect();
        match rest.as_slice() {
            [one] => different.push((*one).clone()),
            [] if zoned && !common.iter().any(|pred| pred.get("In").is_some()) => {
                different.push(json!({"In": "Battlefield"}));
            }
            // An alternative with only the shared predicates holds the others: the union is the shared predicates.
            [] => return Ok(common),
            // A conjunction as one alternative, by De Morgan: not any of the negations.
            many => {
                let negated: Vec<Value> = many.iter().map(|pred| json!({"Not": pred})).collect();
                different.push(json!({"Not": {"AnyOf": negated}}));
            }
        }
    }
    // The choice stands where the first alternative has its own predicate.
    let any = json!({"AnyOf": different});
    let mut placed = false;
    let mut out: Vec<Value> = lists[0]
        .iter()
        .filter_map(|pred| {
            if common.contains(pred) {
                Some(pred.clone())
            } else if placed {
                None
            } else {
                placed = true;
                Some(any.clone())
            }
        })
        .collect();
    if !placed {
        out.push(any);
    }
    // "Legendary creature and planeswalker": a supertype the alternatives share stands before their choice of types.
    if let Some(at) = out.iter().position(|pred| {
        pred["AnyOf"]
            .as_array()
            .is_some_and(|any| any.iter().all(|p| p.get("Type").is_some()))
    }) {
        let (supers, rest): (Vec<Value>, Vec<Value>) = out
            .drain(at..)
            .partition(|pred| pred.get("Supertype").is_some());
        out.extend(supers);
        out.extend(rest);
    }
    Ok(out)
}

/// A card outside the battlefield is its owner's: control in a valid-string becomes ownership.
fn owned_outside(preds: &mut [Value]) {
    for pred in preds {
        if let Some(who) = pred.get("ControlledBy").cloned() {
            *pred = json!({ "OwnedBy": who });
        }
    }
}

/// For a selector of cards outside the battlefield: "permanent" is a card of a permanent type, not an instant or sorcery.
/// `None` when no alternative says permanent; a mixture with other alternatives is a gap.
pub fn permanent_card(spec: &str) -> Tr<Option<Value>> {
    let permanents = spec
        .split(',')
        .filter(|alternative| alternative.trim().split('.').next() == Some("Permanent"))
        .count();
    if permanents == 0 {
        return Ok(None);
    }
    let types = [
        "Artifact",
        "Battle",
        "Creature",
        "Enchantment",
        "Land",
        "Planeswalker",
    ];
    // A permanent type beside "permanent" is inside it.
    let inside = spec
        .split(',')
        .filter(|alternative| {
            let base = alternative.trim().split('.').next().unwrap_or_default();
            types.contains(&base)
        })
        .count();
    if permanents + inside != spec.split(',').count() {
        return unmapped("valid:Permanent-card-beside-other-alternatives");
    }
    let any: Vec<Value> = types.iter().map(|name| json!({"Type": name})).collect();
    Ok(Some(json!({"AnyOf": any})))
}

/// The selector of a spell a line targets on the stack: "permanent" is a permanent spell, not any spell
/// (`Permanent.YouCtrl` is "target permanent spell you control").
pub fn spell_selector(ctx: &Ctx, spec: &str) -> Tr<Vec<Value>> {
    let mut preds = selector_any(ctx, spec)?;
    if let Some(any) = permanent_card(spec)? {
        preds.push(any);
    }
    Ok(preds)
}

/// "Creature card of the chosen type" printed where the script says any card of it (`Card.ChosenType`): a Kindred card
/// of that type is no creature card, so the creature type joins the predicates.
fn fix9_creature_of_chosen_type(ctx: &Ctx, spec: &str, preds: &mut Vec<Value>) {
    let printed = [
        "creature card of the chosen type",
        "creature cards of the chosen type",
    ]
    .iter()
    .any(|words| ctx.oracle.contains(words));
    let untyped = !preds.iter().any(|pred| pred.get("Type").is_some());
    if printed && untyped && spec.split(',').count() == 1 && spec.starts_with("Card.ChosenType") {
        preds.insert(0, json!({"Type": "Creature"}));
    }
}

/// "Zombie creature spell" or "Zombie creature card" printed where the script names only the creature type (`Zombie`): a
/// Kindred card of that type is no creature card, so the creature type joins the predicates.
pub fn fix23_creature_of_subtype(ctx: &Ctx, preds: &mut Vec<Value>) {
    if preds.iter().any(|pred| pred.get("Type").is_some()) {
        return;
    }
    let subtypes: Vec<&str> = preds
        .iter()
        .filter_map(|pred| pred.get("Subtype").and_then(Value::as_str))
        .collect();
    let [subtype] = subtypes[..] else {
        return;
    };
    let printed = ["spell", "card"]
        .iter()
        .any(|noun| ctx.oracle.contains(&format!("{subtype} creature {noun}")));
    if printed {
        preds.insert(0, json!({"Type": "Creature"}));
    }
}

/// Adds "a card of a permanent type" to the predicates of a `Permanent` spec that names no card type of its own.
pub fn fix9_permanent_card(spec: &str, preds: &mut Vec<Value>) -> Tr<()> {
    let permanent = permanent_card(spec)?;
    let is_type = |pred: &Value| pred.get("Type").is_some();
    let typed = preds.iter().any(|pred| {
        is_type(pred)
            || pred
                .get("AnyOf")
                .and_then(Value::as_array)
                .is_some_and(|any| any.iter().all(is_type))
    });
    if !typed {
        preds.extend(permanent);
    }
    Ok(())
}

/// "Put there this turn" outside the battlefield: `EnteredThisTurn` tallies only arrivals on the battlefield, so a card in
/// another zone is selected by its latest arrival from any zone.
fn arrived_outside(preds: &mut [Value]) {
    for pred in preds.iter_mut().filter(|pred| *pred == "EnteredThisTurn") {
        let origins = [
            "Battlefield",
            "Hand",
            "Library",
            "Graveyard",
            "Stack",
            "Exile",
            "Command",
        ];
        *pred = json!({"AnyOf": origins.map(|zone| json!({"ArrivedFrom": zone}))});
    }
}

/// A selector over the cards of a zone: the alternatives with `In(zone)` added when the zone is not the battlefield.
pub fn selector_in(ctx: &Ctx, spec: &str, zone: Option<&str>) -> Tr<Vec<Value>> {
    let spec = &commas(spec);
    let mut preds = selector_any(ctx, spec)?;
    fix9_creature_of_chosen_type(ctx, spec, &mut preds);
    if !matches!(zone, None | Some("Battlefield")) && spec.split(',').count() == 1 {
        fix23_creature_of_subtype(ctx, &mut preds);
    }
    if !matches!(zone, None | Some("Battlefield"))
        && let Some(any) = permanent_card(spec)?
    {
        preds.push(any);
    }
    if !matches!(zone, None | Some("Battlefield")) {
        arrived_outside(&mut preds);
    }
    if !matches!(zone, None | Some("Battlefield" | "Stack")) {
        spell_card(&mut preds);
    }
    match zone {
        None | Some("Battlefield") => {}
        Some(zone @ ("Graveyard" | "Hand" | "Library" | "Exile" | "Command")) => {
            owned_outside(&mut preds);
            preds.push(json!({ "In": zone }));
        }
        // A list of zones (`Graveyard,Exile`): a card in any of them.
        Some(list) if list.split(',').count() > 1 => {
            let zones: Vec<&str> = list.split(',').collect();
            if !zones
                .iter()
                .all(|zone| matches!(*zone, "Graveyard" | "Hand" | "Exile"))
            {
                return unmapped(format!("zone:{list}"));
            }
            owned_outside(&mut preds);
            let any: Vec<Value> = zones.iter().map(|zone| json!({ "In": zone })).collect();
            preds.push(json!({ "AnyOf": any }));
        }
        Some(other) => return unmapped(format!("zone:{other}")),
    }
    Ok(preds)
}

/// A card outside the stack is no spell: "Spell.!Aura" there is an instant or sorcery card.
pub fn spell_card(preds: &mut Vec<Value>) {
    let aura = json!({"Not": {"Subtype": "Aura"}});
    if preds.contains(&json!("Spell")) && preds.contains(&aura) {
        preds.retain(|pred| *pred != json!("Spell") && *pred != aura);
        preds.push(json!({"AnyOf": [{"Type": "Instant"}, {"Type": "Sorcery"}]}));
    }
}

/// The reference a `Defined$` word stands for.
#[allow(clippy::too_many_lines)]
pub fn defined(ctx: &Ctx, word: &str) -> Tr<Value> {
    // "Destroy that creature and this": two objects named side by side are the objects either one stands for.
    if let Some((first, second)) = word.trim().split_once(" & ")
        && !second.contains(" & ")
        && [first, second].iter().all(|part| {
            super::triggered::is_word(part)
                || part.trim().starts_with("Valid ")
                || matches!(
                    part.trim(),
                    "Self"
                        | "Targeted"
                        | "ThisTargetedCard"
                        | "Enchanted"
                        | "Equipped"
                        | "ExiledWith"
                )
        })
    {
        let (first, second) = (defined(ctx, first)?, defined(ctx, second)?);
        if super::valid_atoms::is_player(&first) || super::valid_atoms::is_player(&second) {
            return unmapped(format!("defined:{word}"));
        }
        return Ok(json!({"Each": [{"AnyOf": [{"Is": first}, {"Is": second}]}]}));
    }
    if let Some(spec) = word.trim().strip_prefix("Valid ") {
        return Ok(json!({"Each": selector_any(ctx, spec)?}));
    }
    // "the exiled card": the cards this permanent's effects exiled (CR 607.2a), which the memory Forge keeps them in
    // holds too. The memory is read only to know a line writes it; a memory written before the move holds the object the
    // card was, not the one in exile (CR 400.7), so the engine's own link is what names them.
    if let Some(memory @ ("Imprinted" | "Remembered")) =
        word.trim().strip_suffix(".ExiledWithSource")
    {
        defined(ctx, memory)?;
        return Ok(json!({"Each": [{"ExiledWith": "This"}, {"In": "Exile"}]}));
    }
    // `ValidGraveyard Creature.YouOwn`: the objects of a zone list, read as `Count$Valid<zones>` reads them.
    if let Some(rest) = word.trim().strip_prefix("Valid")
        && let Some((zones, spec)) = rest.split_once(' ')
        && !zones.is_empty()
        && zones.chars().all(|c| c.is_ascii_alphabetic() || c == ',')
    {
        let zones: Vec<&str> = zones.split(',').collect();
        return Ok(json!({"Each": super::count::zone_selector(ctx, &zones, spec)?}));
    }
    // `Targeted.Creature`: the target when it is a creature ("if it's a creature, it can't block this turn").
    if let Some(kind) = word.trim().strip_prefix("Targeted.")
        && matches!(
            kind,
            "Creature" | "Artifact" | "Enchantment" | "Land" | "Planeswalker"
        )
    {
        return Ok(json!({"Each": [{"Is": ctx.last_target()?}, {"Type": kind}]}));
    }
    // `Targeted.Vampire`, `Targeted.powerLE0`: the target while the valid-string selects it as the line resolves.
    if let Some(spec) = word.trim().strip_prefix("Targeted.")
        && !spec.contains("Targeted")
    {
        let mut each = vec![json!({"Is": ctx.last_target()?})];
        each.extend(selector_any(ctx, &format!("Card.{spec}"))?);
        return Ok(json!({ "Each": each }));
    }
    if word.trim() == "TriggeredSpellAbilityTargets"
        && let Some(targeting) = ctx
            .trigger
            .as_ref()
            .and_then(|shape| shape.targeting.clone())
    {
        let mut each = vec![json!({"TargetedBy": "Triggering"})];
        each.extend(targeting);
        return Ok(json!({ "Each": each }));
    }
    if let Some(held) = ctx.delayed_remembered.clone().filter(|_| {
        matches!(
            word.trim(),
            "DelayTriggerRemembered" | "DelayTriggerRememberedLKI" | "DelayedTriggerRemembered"
        )
    }) {
        return Ok(held);
    }
    if let Some(reference) = super::refs::read(ctx, word, super::refs::Scope::Now) {
        return reference;
    }
    match word.trim() {
        "EffectSource" | "Card.EffectSource" if ctx.effect_source => Ok(json!("This")),
        "Tapped" if tapped_alone(ctx.oracle) => Ok(json!("Paid")),
        "Exiled" => super::cost::exiled_paid(ctx, "defined"),
        "OriginalHost" if ctx.granted => Ok(json!("Granter")),
        "ChosenCard" => ctx.chosen_card.as_ref().map_or_else(
            || unmapped("defined:ChosenCard-without-a-choice"),
            |name| Ok(json!({"Bound": name})),
        ),
        "ChosenPlayer" => chosen_player(ctx, "defined:ChosenCard-without-a-choice"),
        "Player.Chosen" => chosen_player(ctx, "defined:Player.Chosen"),
        "Player.IsRemembered" => {
            let held = super::memory::remembered(ctx)?;
            if super::memory::mixes_the_player(ctx, &held) {
                return unmapped("defined:Player.IsRemembered-after-a-remembered-change");
            }
            Ok(held)
        }
        word if super::triggered::is_word(word) => {
            super::triggered::resolve(ctx.trigger.as_ref(), word)
        }
        other => super::valid_more::defined_word(other),
    }
}

/// The reference when it names objects, not players: an effect on objects (pump, animate, gain control) refuses a player.
pub fn objects(reference: Value) -> Tr<Value> {
    let player = match &reference {
        Value::String(word) => matches!(
            word.as_str(),
            "You" | "Opponents" | "EachPlayer" | "AttachedPlayer"
        ),
        Value::Object(map) => map.contains_key("ControllerOf") || map.contains_key("OwnerOf"),
        _ => false,
    };
    if player {
        return unmapped("defined:player-for-an-object-effect");
    }
    Ok(reference)
}

/// The valid-string of a target as Oracle reads it, and whether the target is "from your graveyard" when the script
/// takes it from any graveyard; a mana value the script does not check is a gap.
fn fix16_oracle_target<'a>(
    ctx: &Ctx,
    params: &Params,
    zone: Option<&str>,
    valid: &'a str,
) -> Tr<(&'a str, bool)> {
    let printed = ctx.printed.as_deref().unwrap_or_default();
    let oracle = ctx.oracle.to_lowercase();
    // A script that says "target player" where Oracle says "target opponent" (Dread Rider) follows Oracle.
    let valid = if valid == "Player"
        && printed.contains("target player ")
        && !oracle.contains(printed)
        && oracle.contains(&printed.replace("target player ", "target opponent "))
    {
        "Opponent"
    } else {
        valid
    };
    // "with mana value X or less" that the script does not check (Stir the Grave).
    if !valid.contains("cmcLE") && lacks_mana_value(printed, valid) {
        return unmapped("target:script-lacks-mana-value");
    }
    // A target "from your graveyard" the script takes from any graveyard (Hana Kami).
    let own_graveyard = zone == Some("Graveyard")
        && !params.has("TargetsWithDefinedController")
        && printed.contains("target ")
        && printed.matches("graveyard").count() == 1
        && printed.contains("from your graveyard")
        && ![
            "You", "Opp", "Defined", "Targeted", "Other", "Owner", "Ctrl",
        ]
        .iter()
        .any(|word| valid.contains(word));
    Ok((valid, own_graveyard))
}

/// Whether the printed text says "target <type> card with mana value X or less" of the type `valid` names, so a script
/// without `cmcLE` would take any mana value.
fn lacks_mana_value(printed: &str, valid: &str) -> bool {
    let noun = valid
        .split(['.', '+', ','])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    !noun.is_empty()
        && printed
            .split("target ")
            .skip(1)
            .any(|phrase| phrase.starts_with(&format!("{noun} card with mana value x or less")))
}

/// The target specification `ValidTgts$` and its bounds stand for, as the DSL writes it.
pub fn target_spec(ctx: &Ctx, params: &Params, zone: Option<&str>) -> Tr<Value> {
    let valid = params.get("ValidTgts").unwrap_or_default();
    let other;
    let valid = if matches!(zone, None | Some("Battlefield"))
        && super::any_player::omits_other(ctx.types, ctx.oracle, valid)
    {
        other = super::any_player::with_other(valid);
        other.as_str()
    } else {
        valid
    };
    let (valid, own_graveyard) = fix16_oracle_target(ctx, params, zone, valid)?;
    // A target being chosen reads no other target of its line (`filter::Scope::Targeting`).
    let before = ctx.scope.replace(super::filter::Scope::Targeting);
    let what = target_what(ctx, valid, zone);
    ctx.scope.set(before);
    let mut what = what?;
    if own_graveyard
        && let Some(Value::Array(selector)) = what.get_mut("Object")
        && !selector.iter().any(|pred| pred.get("OwnedBy").is_some())
    {
        selector.push(json!({"OwnedBy": "You"}));
    }
    // Outside the battlefield the controller is the owner ("from your graveyard"), which the text states in its own words.
    if matches!(zone, None | Some("Battlefield"))
        && super::any_player::narrows_target(ctx.oracle, valid)
    {
        return unmapped("target:script-narrower-than-oracle");
    }
    if matches!(zone, None | Some("Battlefield"))
        && !params.has("TargetsWithDefinedController")
        && super::any_player::widens_target(ctx.oracle, valid)
    {
        return unmapped("target:script-wider-than-oracle");
    }
    if let Some(word) = params.get("TargetsWithDefinedController") {
        restrict_to_controller(ctx, word, zone, &mut what)?;
    }
    for (key, rule) in [
        ("TargetsWithSameController", "SameController"),
        ("TargetsWithDifferentControllers", "DifferentControllers"),
        ("TargetsWithDifferentNames", "DifferentNames"),
        ("TargetsWithDifferentCMC", "DifferentManaValues"),
    ] {
        match params.get(key) {
            None | Some("False") => {}
            Some("True") if what.get("Object").is_some() => {
                what = json!({"Together": {"what": what, "rule": rule}});
            }
            Some(other) => return unmapped(format!("key:{key}={other}")),
        }
    }
    // "With total mana value 3 or less": a most for the chosen set, objects only.
    if let Some(most) = params.get("MaxTotalTargetCMC") {
        if what.get("Object").is_none() {
            return unmapped("key:MaxTotalTargetCMC-not-objects");
        }
        let most = amount(ctx, most)?;
        what = json!({"Together": {"what": what, "rule": {"TotalManaValueAtMost": most}}});
    }
    if let Some(earlier) = params.get(super::header::ANOTHER_THAN) {
        let earlier: Vec<u8> = earlier
            .split(',')
            .filter_map(|at| at.trim().parse().ok())
            .collect();
        what = json!({"Another": {"what": what, "earlier": earlier}});
    }
    if let Some(word) = params.get("TargetingPlayer") {
        what = chosen_by(ctx, params, word, &what)?;
    }
    // "Any target chosen at random": one target the game draws; a random number of random targets is not read.
    match params.get("TargetsAtRandom") {
        None | Some("False") => {}
        Some("True") if !params.has("TargetMin") && !params.has("TargetMax") => {
            what = json!({"AtRandom": what});
        }
        Some(_) => return unmapped("key:TargetsAtRandom-shape"),
    }
    let min = params.get("TargetMin");
    let max = params.get("TargetMax");
    let mut spec = json!({ "what": what });
    ctx.as_cast.set(true);
    let read = cast_time_amounts(ctx, params, min, max, &mut spec);
    ctx.as_cast.set(false);
    read?;
    if valid.starts_with(super::header::FOR_EACH) {
        // `per_player_targets` took the "up to one each" bounds off the line; the engine reads min 0 as up to one of each.
        spec["bounds"] = json!({"min": 0, "max": 1});
    }
    Ok(spec)
}

/// The target bounds and the divided total of a target specification, which the engine reads as the spell is cast.
fn cast_time_amounts(
    ctx: &Ctx,
    params: &Params,
    min: Option<&str>,
    max: Option<&str>,
    spec: &mut Value,
) -> Tr<()> {
    if min.is_some() || max.is_some() {
        let min = bound(ctx, min.unwrap_or("1"))?;
        let max = bound(ctx, max.unwrap_or("1"))?;
        if (&min, &max) != (&json!(1), &json!(1)) {
            spec["bounds"] = json!({"min": min, "max": max});
        }
    }
    if let Some(total) = params.get("DividedAsYouChoose") {
        spec["divide"] = amount(ctx, total)?;
    }
    Ok(())
}

/// `TargetingPlayer$`: "target creature of an opponent's choice", "... of that player's choice". The player who chooses
/// is an opponent or a player of the triggering event; a player read from another target of the line is not known while
/// the targets are chosen, and "they control" (`TargetingPlayerControls$`) is not read.
fn chosen_by(ctx: &Ctx, params: &Params, word: &str, what: &Value) -> Tr<Value> {
    if params.has("TargetingPlayerControls") {
        return unmapped("key:TargetingPlayerControls");
    }
    let known = matches!(word, "Opponent" | "Player.Opponent")
        || (ctx.trigger.is_some()
            && matches!(
                word,
                "TriggeredPlayer" | "TriggeredCardController" | "TriggeredDefendingPlayer"
            ));
    if !known {
        return unmapped(format!("key:TargetingPlayer={word}"));
    }
    let who = defined(ctx, word)?;
    Ok(json!({"ChosenBy": {"who": who, "what": what}}))
}

/// `TargetsWithDefinedController$`: the targets are objects that one player controls (owns, outside the battlefield).
fn restrict_to_controller(ctx: &Ctx, word: &str, zone: Option<&str>, what: &mut Value) -> Tr<()> {
    let Some(preds) = what.get_mut("Object").and_then(Value::as_array_mut) else {
        return unmapped("key:TargetsWithDefinedController-for-players");
    };
    // An earlier target of the same spell is read as it was chosen (CR 601.2c): "target player shuffles up to three target
    // cards from their graveyard", "another target creature that player controls".
    let who = match word.trim() {
        "TriggeredCardController"
        | "TriggeredTarget"
        | "TriggeredDefendingPlayer"
        | "TriggeredAttackedTarget"
        | "TriggeredPlayer"
        | "TriggeredSourceController" => defined(ctx, word)?,
        "ParentTarget" if super::frame::parent_is_player(ctx) => ctx.parent()?,
        "ParentTargetedController" if parent_is_one_object(ctx) => {
            json!({"ControllerOf": ctx.parent()?})
        }
        _ => return unmapped(format!("key:TargetsWithDefinedController={word}")),
    };
    let key = if matches!(zone, None | Some("Battlefield")) {
        "ControlledBy"
    } else {
        "OwnedBy"
    };
    preds.push(json!({ key: who }));
    Ok(())
}

/// Whether the parent target is one object, never a player: "that creature's controller" names one player.
pub fn parent_is_one_object(ctx: &Ctx) -> bool {
    ctx.parent_target
        .and_then(|at| ctx.targets.get(usize::from(at)))
        .is_some_and(|spec| spec["what"].get("Object").is_some() && spec.get("bounds").is_none())
}

/// One end of the target bounds of a line: a count, or `Any` for no most.
pub fn bound(ctx: &Ctx, text: &str) -> Tr<Value> {
    if text == "Any" {
        return Ok(Value::Null);
    }
    amount(ctx, text)
}

/// "Target spell or nonland permanent": alternatives that name another zone (`Card.inZoneStack`) beside alternatives of the
/// battlefield. Each alternative is a whole conjunction with its own zone, so the engine looks in every zone named.
fn mixed_zones(ctx: &Ctx, alternatives: &[&str]) -> Tr<Option<Vec<Value>>> {
    fn elsewhere(word: &str) -> bool {
        word.contains("inZoneStack")
    }
    // Another zone beside the stack reads ownership, which the plain selector handles.
    if alternatives
        .iter()
        .any(|word| word.contains("inZone") && !elsewhere(word))
    {
        return Ok(None);
    }
    let outside = alternatives.iter().filter(|word| elsewhere(word)).count();
    if outside == 0 || outside == alternatives.len() {
        return Ok(None);
    }
    let mut parts = Vec::new();
    for word in alternatives {
        let mut preds = selector_any(ctx, word)?;
        if !elsewhere(word) {
            preds.push(json!({"In": "Battlefield"}));
        }
        parts.push(super::count::all_of(preds));
    }
    Ok(Some(vec![json!({"AnyOf": parts})]))
}

/// A target player a fact of the turn holds for (`Player.LostLifeThisTurn`, `Opponent.attackedWithCreaturesThisTurn`):
/// a `PlayerAmong` of the players for whom it holds; another property is no such target.
fn ep28_player_among(word: &str) -> Option<Value> {
    let (head, prop) = word.split_once('.')?;
    let who = match head {
        "Player" => "EachPlayer",
        "Opponent" => "Opponents",
        _ => return None,
    };
    let tally = match prop {
        "LostLifeThisTurn" => "LifeLost",
        "attackedWithCreaturesThisTurn" => "Attackers",
        "wasDealtDamageThisTurn" => "DamageTaken",
        _ => return None,
    };
    let test = json!({"Compare": {"left": {"Tallied": {"who": "You", "what": tally}}, "op": "Ge", "right": 1}});
    Some(json!({"PlayerAmong": {"PlayersWhere": {"who": who, "test": test}}}))
}

/// "Any target that was dealt damage this turn" (`Any.wasDealtDamageThisTurn`): the creatures, planeswalkers and battles
/// with the property and the players for whom the same fact of the turn holds; a property no player has is not read.
fn dk26_any_target_where(ctx: &Ctx, word: &str, zone: Option<&str>) -> Tr<Vec<Value>> {
    let Some(prop) = word.strip_prefix("Any.") else {
        return unmapped(format!("valid-target:{word}"));
    };
    // A property of cards a player never has ("any other target", "any target that isn't a Dragon"): every player.
    let negated_card_property = prop.strip_prefix('!').is_some_and(|rest| {
        matches!(rest, "EnchantedBy" | "IsCommander") || ctx.world.subtypes.contains(rest)
    });
    let players = if negated_card_property {
        json!("Player")
    } else if let Some(among) = ep28_player_among(&format!("Player.{prop}")) {
        among
    } else {
        return unmapped(format!("valid-target:{word}"));
    };
    let objects = format!("Creature.{prop},Planeswalker.{prop},Battle.{prop}");
    Ok(vec![
        json!({"Object": selector_in(ctx, &objects, zone)?}),
        players,
    ])
}

/// Whether the card text says "target player" and names no opponent anywhere outside reminder text.
fn player_printed(oracle: &str) -> bool {
    let text = super::oracle::normalise(oracle, "");
    text.contains("target player") && !text.contains("opponent")
}

fn target_what(ctx: &Ctx, valid: &str, zone: Option<&str>) -> Tr<Value> {
    // "Up to one target of each player" (`header::per_player_targets`).
    if let Some(rest) = valid.strip_prefix(super::header::FOR_EACH) {
        let Some((players, objects)) = rest.split_once('>') else {
            return unmapped("key:TargetsForEachPlayer=shape");
        };
        let what = selector_in(ctx, objects, zone)?;
        return Ok(json!({"PerPlayer": {"players": players, "what": what}}));
    }
    let alternatives: Vec<&str> = valid.split(',').collect();
    let players = |word: &str| {
        matches!(word, "Any" | "Player" | "Opponent" | "Player.Opponent")
            || word.starts_with("Any.")
            || ep28_player_among(word).is_some()
    };
    if alternatives.iter().all(|word| !players(word)) {
        if matches!(zone, None | Some("Battlefield"))
            && let Some(preds) = mixed_zones(ctx, &alternatives)?
        {
            return Ok(json!({"Object": preds}));
        }
        return Ok(json!({"Object": selector_in(ctx, valid, zone)?}));
    }
    let mut kinds = Vec::new();
    for word in alternatives {
        kinds.push(match word {
            "Any" => json!("AnyTarget"),
            "Player" => json!("Player"),
            // A script may target an opponent where the card says "target player" (Aggressive Sabotage).
            "Opponent" | "Player.Opponent" if player_printed(ctx.oracle) => json!("Player"),
            "Opponent" | "Player.Opponent" => json!("Opponent"),
            other if other.starts_with("Any.") => {
                kinds.extend(dk26_any_target_where(ctx, other, zone)?);
                continue;
            }
            other => match ep28_player_among(other) {
                Some(among) => among,
                None => json!({"Object": selector_in(ctx, other, zone)?}),
            },
        });
    }
    match kinds.as_slice() {
        [only] => Ok(only.clone()),
        _ => Ok(json!({ "Either": kinds })),
    }
}

/// [`subject`] of a verb Forge resolves on its defined objects before its targets (`PutCounter`, `Pump`): beside a
/// target, a `Defined$` word other than `Targeted` names what the line acts on, and the target is only chosen (for an
/// amount to read: "Put a loyalty counter on ~ for each creature target opponent controls").
pub fn defined_or_target(
    ctx: &mut Ctx,
    params: &Params,
    default: &str,
    zone: Option<&str>,
) -> Tr<Value> {
    match params.get("Defined") {
        Some(word) if params.has("ValidTgts") && word != "Targeted" => {
            let spec = target_spec(ctx, params, zone)?;
            ctx.target(spec)?;
            defined(ctx, word)
        }
        _ => subject(ctx, params, default, zone),
    }
}

/// The reference to what an ability line acts on: its target (`ValidTgts$`, declared on the context) or its
/// `Defined$` word, which is `default` when the line has none.
pub fn subject(ctx: &mut Ctx, params: &Params, default: &str, zone: Option<&str>) -> Tr<Value> {
    if params.has("ValidTgts") {
        let spec = target_spec(ctx, params, zone)?;
        return ctx.target(spec);
    }
    let word = params.get("Defined").unwrap_or(default);
    if word.is_empty() {
        let api = ["SP", "AB", "DB"]
            .iter()
            .find_map(|head| params.get(head))
            .unwrap_or("?");
        return unmapped(format!("defined:none-for-{api}"));
    }
    defined(ctx, word)
}

/// The memory a base word of a valid-string reads (`Remembered.sameName`, `Imprinted.Creature`).
fn memory_head(head: &str) -> Option<super::memory::Slot> {
    match head {
        "Remembered" | "RememberedCard" => Some(super::memory::Slot::Remembered),
        "Imprinted" => Some(super::memory::Slot::Imprinted),
        _ => None,
    }
}

/// The base `Targeted` (or a memory) of a valid-string: the objects themselves, the cards that share a name with one of
/// them (`sameName`, which leaves them out beside `Other`) or what is attached to them (`Attached`); the properties left
/// apply to those objects.
fn targeted_base(target: &Value, props: &str) -> (Vec<Value>, Vec<String>) {
    let mut rest = split_properties(props);
    let mut take = |word: &str| {
        let found = rest.iter().any(|prop| prop == word);
        rest.retain(|prop| prop != word);
        found
    };
    let (same_name, attached, other) = (take("sameName"), take("Attached"), take("Other"));
    take("Self");
    let mut preds = Vec::new();
    if same_name {
        preds.push(json!({"SharesName": target}));
        if other {
            preds.push(json!({"Not": {"Is": target}}));
        }
    } else if attached {
        preds.push(json!({"AttachedTo": target}));
        if other {
            preds.push(json!("Other"));
        }
    } else {
        preds.push(json!({"Is": target}));
        if other {
            preds.push(json!("Other"));
        }
    }
    (preds, rest)
}

/// The player the line or the source chose: a name an earlier step bound, else the one the source chose as it entered.
pub(super) fn chosen_player(ctx: &Ctx, gap: &str) -> Tr<Value> {
    // `ChoosePlayer` binds `player…`; a card or a source chosen later is no player.
    if let Some(name) = &ctx.chosen_card {
        return if name.starts_with("player") {
            Ok(json!({"Bound": name}))
        } else {
            unmapped(gap)
        };
    }
    if ctx.memory.entered.player {
        return Ok(json!("Chosen"));
    }
    unmapped(gap)
}

/// Whether the card's only cost that picks permanents is tapping one ("Tap an untapped creature you control"), so the
/// permanent paid is the one tapped.
pub(super) fn tapped_alone(oracle: &str) -> bool {
    let lower = oracle.to_lowercase();
    lower.matches("tap an untapped ").count() + lower.matches("tap another untapped ").count() == 1
        && !lower.contains("sacrifice")
        && !lower.contains("discard")
        && !lower.contains("exile a")
        && !lower.contains("reveal")
        && !lower.contains("return")
}
