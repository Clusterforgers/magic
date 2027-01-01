//! Static abilities: an `S:` line as the DSL's `Static`, `Rule` or `CostModifier` ability.

use serde_json::{Value, json};

use super::amount::amount;
use super::condition::{condition, strip};
use super::cost::cost;
use super::ctx::{Ctx, Tr, check_keys, unmapped};
use super::keyword::keyword_value;
use super::keyword_prevent::{Prevention, prevention};
use super::valid::{defined, selector_any, selector_in};
use crate::forge::script::Params;

/// The spells cast this turn that a condition of a line about spells on the stack counts are those cast before the spell it
/// affects: "the first spell you cast each turn" is about the spell itself, which a cast trigger already finds logged.
fn before_itself(mut condition: Value) -> Value {
    match &mut condition {
        Value::Object(fields) => {
            for (key, inner) in fields.iter_mut() {
                if key == "Tally"
                    && inner.get("event") == Some(&json!("SpellCast"))
                    && let Some(filter) = inner.get_mut("filter").and_then(Value::as_array_mut)
                {
                    filter.push(json!({"Not": {"Is": "Affected"}}));
                } else {
                    *inner = before_itself(inner.take());
                }
            }
        }
        Value::Array(items) => {
            for inner in items.iter_mut() {
                *inner = before_itself(inner.take());
            }
        }
        _ => {}
    }
    condition
}

/// A static line as one ability; a line that needs two (a modification and a rule) is a gap here.
pub fn static_line(ctx: &mut Ctx, body: &str) -> Tr<Value> {
    let found = static_lines(ctx, body)?;
    if found.is_array() {
        return unmapped("static:two-abilities");
    }
    Ok(found)
}

/// A static line as an ability, or an array of abilities when the line states a modification and a rule.
pub fn static_lines(ctx: &mut Ctx, body: &str) -> Tr<Value> {
    ctx.reset();
    let all = Params::parse(body);
    if let Some(split) = you_and_objects(&all) {
        let mut out = Vec::new();
        for part in split {
            match static_lines(ctx, &part)? {
                Value::Array(items) => out.extend(items),
                one => out.push(one),
            }
        }
        return Ok(Value::Array(out));
    }
    if let Some(found) = super::statics_exert::exert(ctx, &all) {
        return found;
    }
    if let Some(found) = super::e15f_words::entered_as_line(ctx, &all) {
        return found;
    }
    let condition = condition(ctx, &all)?;
    let condition = match (condition, all.get("Affected")) {
        (Some(earlier), Some(word)) if is_pair(word) => Some(json!({"All": [earlier, paired()]})),
        (None, Some(word)) if is_pair(word) => Some(paired()),
        (other, _) => other,
    };
    let condition = match condition {
        Some(found) if all.get("AffectedZone") == Some("Stack") => Some(before_itself(found)),
        other => other,
    };
    let p = strip(&all);
    if let Some(found) = super::statics_castonly::cast_only(&p, condition.as_ref()) {
        return found;
    }
    let mut ability = match super::e18a_first::instant_activation(&p)
        .or_else(|| super::statics_rules::rule(ctx, &p))
    {
        Some(found) => found?,
        None => by_mode(ctx, &p)?,
    };
    if condition.is_some() && ability.pointer("/Static/defining").is_some() {
        return unmapped("key:Static.Continuous.defining-with-condition");
    }
    // A permission used once a turn holds only on its controller's own turns: "your turn" adds nothing.
    let once = ability.pointer("/Rule/rule/MayCast/once") == Some(&json!(true));
    let condition = condition.filter(|found| !(once && *found == json!("YourTurn")));
    if let Some(condition) = condition {
        let parts = match &mut ability {
            Value::Array(items) => items.iter_mut().collect(),
            single => vec![single],
        };
        for part in parts {
            if let Some(inner) = part.as_object_mut().and_then(|o| o.values_mut().next()) {
                inner["condition"] = match inner.get("condition") {
                    Some(earlier) => json!({"All": [earlier, condition.clone()]}),
                    None => condition.clone(),
                };
            }
        }
    }
    super::statics_cast::ep27_self_flash_written(&ability, all.get("Description"))?;
    Ok(ability)
}

/// A continuous line that affects "You" and other objects (`Affected$ You,Planeswalker.YouCtrl`) as one line for the player and
/// one for the rest: the player is no object of a selector.
fn you_and_objects(p: &Params) -> Option<Vec<String>> {
    if p.get("Mode") != Some("Continuous") || p.has("AffectedDefined") || p.has("AffectedZone") {
        return None;
    }
    let affected = p.get("Affected")?;
    let (you, rest): (Vec<&str>, Vec<&str>) = affected.split(',').partition(|word| *word == "You");
    if you.is_empty() || rest.is_empty() {
        return None;
    }
    let line = |value: String| {
        let body: Vec<String> = p
            .iter()
            .map(|(key, old)| format!("{key}$ {}", if key == "Affected" { &value } else { old }))
            .collect();
        body.join(" | ")
    };
    Some(vec![line("You".to_owned()), line(rest.join(","))])
}

/// The ability of a static line by its mode.
fn by_mode(ctx: &mut Ctx, p: &Params) -> Tr<Value> {
    if let Some(found) = super::effects_animate::animate_words(ctx, p) {
        return found;
    }
    if let Some(found) = super::statics_combat::ability(ctx, p) {
        return found;
    }
    Ok(match p.get("Mode").unwrap_or_default() {
        // "You may look at the cards exiled with ~, and you may play lands and cast spells from among them": the look
        // and the permission are two rules of the same cards.
        "Continuous"
            if p.has("MayPlay") && p.has("MayLookAt") && p.get("AffectedZone") == Some("Exile") =>
        {
            let look = super::statics_look::exiled(p, None)?;
            let play = by_mode(ctx, &p.without(&["MayLookAt"]))?;
            if play.pointer("/Rule/from").is_some() {
                return unmapped("key:Static.MayPlay.MayLookAt-EffectZone");
            }
            json!([play, {"Rule": {"rule": look}}])
        }
        // "You may cast ~ from your graveyard or from exile": one permission of the card for each zone it is in.
        "Continuous"
            if p.has("MayPlay")
                && matches!(
                    p.get("AffectedZone"),
                    Some("Exile,Graveyard" | "Graveyard,Exile")
                )
                && p.get("Affected") == Some("Card.Self")
                && p.get("EffectZone") == p.get("AffectedZone") =>
        {
            let mut rules = Vec::new();
            for zone in ["Graveyard", "Exile"] {
                let one = p
                    .without(&["AffectedZone", "EffectZone"])
                    .with("AffectedZone", zone)
                    .with("EffectZone", zone);
                rules.push(by_mode(ctx, &one)?);
            }
            Value::Array(rules)
        }
        "Continuous" if p.has("MayPlay") => {
            let mut rule = json!({"Rule": {"rule": super::mayplay::may_cast(ctx, p, None)?}});
            if let Some(zone) = super::mayplay::effect_zone(p)? {
                rule["Rule"]["from"] = json!(zone);
            }
            rule
        }
        "Continuous" => continuous(ctx, p)?,
        "CantAttack" => restriction(ctx, p, &["CantAttack"])?,
        "CantBlock" => restriction(ctx, p, &["CantBlock"])?,
        "CantAttack,CantBlock" | "CantBlock,CantAttack" => {
            restriction(ctx, p, &["CantAttack", "CantBlock"])?
        }
        "CantBlockBy" => cant_block_by(ctx, p)?,
        "MustAttack" => must_act(ctx, p, "MustAttack")?,
        "MustBlock" => must_act(ctx, p, "MustBlock")?,
        "ReduceCost" => cost_modifier(ctx, p, "Reduce")?,
        "RaiseCost" => cost_modifier(ctx, p, "Increase")?,
        "AlternativeCost" => match super::e18a_first::free_activation(p) {
            Some(found) => found?,
            None => super::statics_alt::alternative_cost(ctx, p)?,
        },
        "OptionalCost" => super::statics_alt::optional_cost(ctx, p)?,
        "UnspentMana" => super::ep24_mana::ep24_unspent_mana(p)?,
        "ManaConvert" => super::ep24_mana::ep24_mana_convert(ctx, p)?,
        // "If you would flip a coin, instead flip two coins and ignore one."
        "FlipCoinDoubler" => {
            super::ctx::only(p, "FlipCoinDoubler", &["Mode", "ValidPlayer"])?;
            if p.get("ValidPlayer") != Some("You") {
                return unmapped("key:Static.FlipCoinDoubler.ValidPlayer");
            }
            json!({"Rule": {"rule": {"FlipTwoCoins": "You"}}})
        }
        other => return unmapped(format!("static:{other}")),
    })
}

/// Refuses a key the mode does not read.
fn keys(p: &Params, mode: &str, read: &[&str]) -> Tr<()> {
    check_keys(p, &format!("Static.{mode}"), read, |key, _| key == "Mode")
}

/// The objects a static line affects: `Affected$` or `AffectedDefined$`.
fn affected(ctx: &Ctx, p: &Params) -> Tr<Value> {
    if p.has("AffectedZone") && (p.has("AffectedDefined") || !p.has("Affected")) {
        return unmapped("key:Static.Continuous.AffectedZone-without-Affected");
    }
    match (p.get("AffectedDefined"), p.get("Affected")) {
        (Some(word), None | Some("Creature" | "Card" | "Permanent")) => static_defined(ctx, word),
        (Some(word), Some(_))
            if matches!(word, "Self" | "Enchanted" | "Equipped" | "AttachedBy Self") =>
        {
            static_defined(ctx, word)
        }
        (Some(_), Some(_)) => unmapped("static-affected:Defined+Affected"),
        (None, Some("You")) if !p.has("AffectedZone") => Ok(json!("You")),
        (None, Some("Player")) if !p.has("AffectedZone") => Ok(json!("EachPlayer")),
        (None, Some("Opponent")) if !p.has("AffectedZone") => Ok(json!("Opponents")),
        // Every zone only in the wording the writer reads back.
        (None, Some(_))
            if p.get("AffectedZone") == Some("All")
                && !p.get("Description").is_some_and(|text| {
                    text.contains(". The same is true for ")
                        || (p.get("Affected") == Some("Land.YouCtrl")
                            && text.starts_with(
                                "Lands you control and land cards you own that aren't on the battlefield ",
                            ))
                }) =>
        {
            unmapped("key:Static.Continuous.AffectedZone=All")
        }
        (None, Some(valid)) => zoned(ctx, valid, p.get("AffectedZone")),
        (None, None) if p.get("CharacteristicDefining") == Some("True") => Ok(json!("This")),
        (None, None) => unmapped("static-affected:none"),
    }
}

fn static_defined(ctx: &Ctx, word: &str) -> Tr<Value> {
    match word {
        // What this permanent is attached to: the enchanted or equipped object.
        "AttachedBy Self" => Ok(json!("Attached")),
        "Self" | "Enchanted" | "Equipped" => defined(ctx, word),
        other => unmapped(format!("static-affected:{other}")),
    }
}

/// The condition an `Affected$` refinement of a defined object states: "it has first strike while it attacks" affects the
/// object only while it matches the valid-string. A plain type word adds none.
fn refinement(ctx: &Ctx, p: &Params, subject: &Value) -> Tr<Option<Value>> {
    let (Some(_), Some(valid)) = (p.get("AffectedDefined"), p.get("Affected")) else {
        return Ok(None);
    };
    // An Aura that may enchant a noncreature permanent states the creature condition ("As long as enchanted permanent
    // is a creature, it has lifelink"); on a creature-only Aura the type word adds none.
    let creature_condition = valid == "Creature"
        && p.get("AffectedDefined") == Some("Enchanted")
        && p.get("Description")
            .is_some_and(|text| text.starts_with("As long as enchanted permanent is a creature"));
    // Any other keyword grant to a creature from an Aura that may enchant a noncreature has no condition to write.
    if valid == "Creature"
        && !creature_condition
        && p.get("AffectedDefined") == Some("Enchanted")
        && p.has("AddKeyword")
        && enchants_a_noncreature(ctx)
    {
        return unmapped("key:Static.Continuous.creature-of-an-enchanted-permanent");
    }
    if matches!(valid, "Creature" | "Card" | "Permanent") && !creature_condition {
        return Ok(None);
    }
    // "Enchanted artifact is a creature": an Aura that enchants only artifacts has no condition to state.
    if p.get("AffectedDefined") == Some("Enchanted") && enchants_only(ctx, valid) {
        return Ok(None);
    }
    if p.has("AffectedZone") {
        return unmapped("key:Static.Continuous.AffectedZone-with-AffectedDefined");
    }
    let selector = selector_any(ctx, valid)?;
    Ok(Some(
        json!({"Matches": {"subject": subject, "selector": selector}}),
    ))
}

/// Whether the face's `K:Enchant:` line names the one kind `valid`.
fn enchants_only(ctx: &Ctx, valid: &str) -> bool {
    ctx.keywords.iter().any(|keyword| {
        keyword
            .strip_prefix("Enchant:")
            .is_some_and(|rest| rest.split(':').next() == Some(valid))
    })
}

/// Whether the face's `K:Enchant:` line lets the Aura enchant something other than a creature ("Enchant permanent"); a
/// Vehicle counts as a creature, as the Auras that enchant one make it a creature.
fn enchants_a_noncreature(ctx: &Ctx) -> bool {
    ctx.keywords.iter().any(|keyword| {
        keyword.strip_prefix("Enchant:").is_some_and(|rest| {
            let kinds = rest.split(':').next().unwrap_or_default();
            kinds
                .split(',')
                .any(|kind| !kind.starts_with("Creature") && kind != "Vehicle")
        })
    })
}

/// The objects of a valid-string in the zone `AffectedZone$` names: a single zone other than the battlefield, whose cards
/// the layers hold like permanents.
fn zoned(ctx: &Ctx, valid: &str, zone: Option<&str>) -> Tr<Value> {
    match zone {
        None | Some("Battlefield") => affected_valid(ctx, valid),
        Some(zone @ ("Hand" | "Graveyard" | "Exile" | "Library")) => {
            Ok(json!({"Each": selector_in(ctx, valid, Some(zone))?}))
        }
        Some("Stack") => {
            let mut preds = selector_any(ctx, valid)?;
            preds.push(json!({"In": "Stack"}));
            Ok(json!({"Each": preds}))
        }
        // "Creatures you control are artifacts ... The same is true for creature spells you control and creature cards you
        // own that aren't on the battlefield": the objects of every zone, a card outside the battlefield controlled by its
        // owner.
        Some("All") if valid.ends_with(".YouCtrl") && !valid.contains(',') => {
            let mut preds = selector_any(ctx, valid)?;
            // A spell you own that another player casts is a card you own that isn't on the battlefield; a land is never
            // a spell.
            let yours = json!({"ControlledBy": "You"});
            if let (false, Some(at)) = (
                valid == "Land.YouCtrl",
                preds.iter().position(|pred| *pred == yours),
            ) {
                preds.splice(
                    at..=at,
                    [
                        json!({"AnyOf": [yours.clone(), {"OwnedBy": "You"}]}),
                        json!({"AnyOf": [yours, {"Not": {"In": "Battlefield"}}]}),
                    ],
                );
            }
            let zones: Vec<Value> = EP22_ZONES.iter().map(|zone| json!({"In": zone})).collect();
            preds.push(json!({"AnyOf": zones}));
            Ok(json!({"Each": preds}))
        }
        Some(other) => unmapped(format!("key:Static.Continuous.AffectedZone={other}")),
    }
}

/// Every zone a card can be in during a game, in the order the selector lists them.
const EP22_ZONES: [&str; 7] = [
    "Battlefield",
    "Stack",
    "Hand",
    "Library",
    "Graveyard",
    "Exile",
    "Command",
];

fn affected_valid(ctx: &Ctx, word: &str) -> Tr<Value> {
    match word {
        word if is_pair(word) => Ok(pair()),
        "Card.Self" | "Creature.Self" => Ok(json!("This")),
        "Card.EnchantedBy" | "Creature.EnchantedBy" | "Card.EquippedBy" | "Creature.EquippedBy" => {
            Ok(json!("Attached"))
        }
        "You" | "Player" | "Opponent" => unmapped(format!("static-affected:{word}")),
        valid => Ok(json!({"Each": selector_any(ctx, valid)?})),
    }
}

/// The creature with soulbond and the one it is paired with: `Affected$` of a soulbond line.
fn is_pair(word: &str) -> bool {
    matches!(
        word,
        "Creature.PairedWith,Creature.Self+Paired" | "Creature.PairedWith,Card.Self+Paired"
    )
}

fn pair() -> Value {
    json!({"Each": [{"AnyOf": ["This", {"PairedWith": "This"}]}]})
}

/// The condition of a soulbond line: the card itself is paired.
fn paired() -> Value {
    json!({"Matches": {"subject": "This", "selector": ["Paired"]}})
}

/// The keys a continuous static line reads.
const CONTINUOUS: [&str; 34] = [
    "Goad",
    "RemoveType",
    "AddReplacementEffect",
    "CantHaveKeyword",
    "RemoveCardTypes",
    "RemoveLandTypes",
    "CanBlockAmount",
    "CanBlockAny",
    "GainsAbilitiesOf",
    "GainsAbilitiesOfZones",
    "AddStaticAbility",
    "RemoveCreatureTypes",
    "AddAllCreatureTypes",
    "AddHiddenKeyword",
    "AddSVar",
    "AffectedZone",
    "AddAbility",
    "AddTrigger",
    "AddType",
    "Affected",
    "AffectedDefined",
    "AddPower",
    "AddToughness",
    "SetPower",
    "SetToughness",
    "AddKeyword",
    "RemoveKeyword",
    "RemoveAllAbilities",
    "EffectZone",
    "CharacteristicDefining",
    "GainControl",
    "AddType",
    "SetColor",
    "AddColor",
];

/// The amount of a power or toughness change; one named `AffectedX` is worked out for each object the line affects.
fn stat(ctx: &Ctx, text: &str) -> Tr<Value> {
    let value = amount(ctx, text)?;
    if text.trim_start_matches('-').starts_with("AffectedX") {
        return Ok(per_affected(value));
    }
    Ok(value)
}

/// An amount read from the object each change applies to: `This` and `Other` of its selectors name that object.
fn per_affected(value: Value) -> Value {
    let is_affected = || json!({"Is": "Affected"});
    match value {
        Value::String(word) if word == "This" => json!("Affected"),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| match item.as_str() {
                    Some("This") => is_affected(),
                    Some("Other") => json!({"Not": is_affected()}),
                    _ => per_affected(item),
                })
                .collect(),
        ),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, item)| (key, per_affected(item)))
                .collect(),
        ),
        other => other,
    }
}

#[allow(clippy::too_many_lines)]
fn continuous(ctx: &mut Ctx, p: &Params) -> Tr<Value> {
    keys(p, "Continuous", &CONTINUOUS)?;
    let affected = affected(ctx, p)?;
    let refinement = refinement(ctx, p, &affected)?;
    let mut mods = Vec::new();
    // A hidden keyword that is a rule of combat (`CARDNAME must be blocked if able.`) is a rule beside the modifications.
    let mut quirk: Option<Value> = None;
    // A prevention keyword (`Prevent all damage that would be dealt by CARDNAME.`) is a replacement of this permanent.
    let mut prevented = Vec::new();
    if p.has("AddPower") || p.has("AddToughness") {
        let power = stat(ctx, p.get("AddPower").unwrap_or("0"))?;
        let toughness = stat(ctx, p.get("AddToughness").unwrap_or("0"))?;
        mods.push(json!({"ModifyPT": {"power": power, "toughness": toughness}}));
    }
    match (p.get("SetPower"), p.get("SetToughness")) {
        (Some(power), Some(toughness)) => {
            let (power, toughness) = (stat(ctx, power)?, stat(ctx, toughness)?);
            mods.push(json!({"SetPT": {"power": power, "toughness": toughness}}));
        }
        (None, None) => {}
        // "Enchanted creature has base power 0": the other half stays what it is (CR 613.4b).
        (Some(power), None) if p.get("CharacteristicDefining").is_none() => {
            mods.push(json!({"SetPower": stat(ctx, power)?}));
        }
        (None, Some(toughness)) if p.get("CharacteristicDefining").is_none() => {
            mods.push(json!({"SetToughness": stat(ctx, toughness)?}));
        }
        (power, toughness) => {
            let (power, toughness) = half_stats(ctx, p, power, toughness)?;
            mods.push(json!({"SetPT": {"power": power, "toughness": toughness}}));
        }
    }
    for (key, variant) in [
        ("AddKeyword", "AddKeyword"),
        ("RemoveKeyword", "RemoveKeyword"),
    ] {
        if let Some(keywords) = p.get(key) {
            ctx.own_cost_ok.set(variant == "AddKeyword");
            let mut words: Vec<&str> = keywords.split('&').collect();
            if variant == "AddKeyword" {
                words.retain(|word| match prevention(word) {
                    Some(found) => {
                        prevented.push(found);
                        false
                    }
                    None => true,
                });
            }
            let found: Tr<Vec<Value>> = words.iter().map(|word| keyword_value(ctx, word)).collect();
            ctx.own_cost_ok.set(false);
            for keyword in found? {
                mods.push(json!({ variant: keyword }));
            }
        }
    }
    if let Some(words) = p.get("CantHaveKeyword") {
        locked(&mut mods, p.get("RemoveKeyword"), words)?;
    }
    if let Some(word) = p.get("AddHiddenKeyword") {
        // Only the combat restrictions have a modification; any other hidden keyword is another rule.
        match word.trim_end_matches('.') {
            "CARDNAME can't block" => mods.push(json!("CantBlock")),
            "CARDNAME can't attack" => mods.push(json!("CantAttack")),
            "CARDNAME can't attack or block" => {
                mods.extend([json!("CantAttack"), json!("CantBlock")]);
            }
            // The static line keeps the permanent tapped for as long as it applies ("enchanted creature doesn't untap").
            "This card doesn't untap during your next untap step"
                if ctx
                    .oracle
                    .contains("doesn't untap during its controller's untap step") =>
            {
                mods.push(json!("DoesntUntap"));
            }
            other => match combat_quirk(other) {
                Some(found) => quirk = Some(found),
                None => return unmapped("key:Static.Continuous.AddHiddenKeyword"),
            },
        }
    }
    mods.extend(super::statics_combat::block_capacity(p)?);
    if p.get("RemoveAllAbilities") == Some("True") {
        mods.push(json!("LoseAbilities"));
    }
    if p.get("Goad") == Some("True") {
        mods.push(json!("Goaded"));
    }
    match p.get("GainControl") {
        None => {}
        Some("You") => mods.push(json!({"SetController": "You"})),
        Some(other) => return unmapped(format!("key:Static.Continuous.GainControl={other}")),
    }
    match p.get("SetColor") {
        // The colour the card's controller chose as it entered.
        Some("ChosenColor") if ctx.memory.entered.color => mods.push(json!("SetChosenColor")),
        Some(colors) => mods.push(json!({"SetColors": color_set(colors)?})),
        None => {}
    }
    if let Some(colors) = p.get("AddColor") {
        if colors == "Colorless" {
            return unmapped("key:Static.Continuous.AddColor=Colorless");
        }
        mods.push(json!({"AddColors": color_set(colors)?}));
    }
    let remove = p.get("RemoveCreatureTypes") == Some("True");
    let (remove_cards, remove_lands) = (
        p.get("RemoveCardTypes") == Some("True"),
        p.get("RemoveLandTypes") == Some("True"),
    );
    // "Isn't a creature" (the Theros gods): only a card type goes; a supertype or subtype taken away has no modification.
    if let Some(removed) = p.get("RemoveType") {
        for word in removed.split(',').map(str::trim) {
            if !super::ctx::CARD_TYPES.contains(&word) {
                return unmapped("key:Static.Continuous.RemoveType");
            }
            mods.push(json!({ "RemoveType": word }));
        }
    }
    match p.get("AddType") {
        Some(types) => mods.extend(added_types(ctx, types, remove)?),
        None if remove => mods.push(json!({"SetCreatureTypes": []})),
        None => {}
    }
    if remove_cards {
        // The card types the line adds are the only ones left (CR 205.1a).
        let kept: Vec<Value> = mods
            .iter()
            .filter_map(|m| m.get("AddType").cloned())
            .collect();
        if kept.is_empty() {
            return unmapped("key:Static.Continuous.RemoveCardTypes-without-AddType");
        }
        mods.retain(|m| m.get("AddType").is_none());
        mods.push(json!({ "SetTypes": kept }));
    }
    if remove_lands {
        // The land types the line adds are the only ones left (CR 305.7).
        let land = |m: &Value| {
            m.get("AddSubtype")
                .and_then(Value::as_str)
                .is_some_and(|name| mtg_core::card::LAND_TYPES.contains(&name))
        };
        let kept: Vec<Value> = mods
            .iter()
            .filter(|m| land(m))
            .filter_map(|m| m.get("AddSubtype").cloned())
            .collect();
        mods.retain(|m| !land(m));
        // "Enchanted land is the chosen type": the land types go first, then the chosen one is added (the changes
        // apply in order).
        match mods.iter().position(|m| m == "AddChosenSubtype") {
            Some(at) if kept.is_empty() => mods.insert(at, json!({ "SetLandTypes": [] })),
            _ => mods.push(json!({ "SetLandTypes": kept })),
        }
    }
    if p.get("AddAllCreatureTypes") == Some("True") {
        mods.push(json!("AddAllCreatureTypes"));
    }
    for (key, trigger) in [("AddAbility", false), ("AddTrigger", true)] {
        if let Some(names) = p.get(key) {
            mods.extend(granted(ctx, names, trigger)?);
        }
    }
    if let Some(valid) = p.get("GainsAbilitiesOf") {
        mods.push(gains_abilities(ctx, p, valid)?);
    }
    if let Some(names) = p.get("AddStaticAbility") {
        mods.extend(granted_statics(ctx, names)?);
    }
    if let Some(names) = p.get("AddReplacementEffect") {
        for name in names.split('&').map(str::trim) {
            let Some(text) = ctx.svar(name).map(str::to_owned) else {
                return unmapped("key:Static.Continuous.AddReplacementEffect-not-a-part");
            };
            mods.extend(
                given_replacement(ctx, &text)?
                    .into_iter()
                    .map(|ability| json!({"GrantAbility": ability})),
            );
        }
    }
    let rule = quirk.map(|quirk| {
        let mut rule = json!({"rule": {"Combat": {"who": affected, "quirk": quirk}}});
        if let Some(refinement) = &refinement {
            rule["condition"] = refinement.clone();
        }
        json!({ "Rule": rule })
    });
    let replacements = prevented_replacements(p, &affected, refinement.is_some(), &prevented)?;
    if mods.is_empty() && !replacements.is_empty() {
        return Ok(match rule {
            Some(rule) => Value::Array([vec![rule], replacements].concat()),
            None if replacements.len() == 1 => replacements.into_iter().next().unwrap_or_default(),
            None => Value::Array(replacements),
        });
    }
    if mods.is_empty() {
        return rule.map_or_else(|| unmapped("static:Continuous-nothing"), Ok);
    }
    // Only the keywords a player can have apply to players; any other change would be lost.
    if matches!(affected.as_str(), Some("You" | "EachPlayer" | "Opponents"))
        && !mods.iter().all(|m| {
            m.get("AddKeyword")
                .is_some_and(|k| k == "Hexproof" || k == "Shroud")
        })
    {
        return unmapped(format!(
            "static-affected:{}",
            p.get("Affected").unwrap_or_default()
        ));
    }
    // An Aura that adds types and a size: the types first, the size after them (layers 4 and 7b).
    if affected == "Attached"
        && mods.iter().all(|m| {
            ["SetPT", "AddType", "AddSubtype"]
                .iter()
                .any(|key| m.get(key).is_some())
        })
    {
        mods.sort_by_key(|m| m.get("SetPT").is_some());
    }
    let mut ability = json!({"affected": affected, "mods": mods});
    if let Some(refinement) = refinement {
        ability["condition"] = refinement;
    }
    match p.get("EffectZone") {
        None | Some("Battlefield") => {}
        Some(zone @ ("Graveyard" | "Hand" | "Exile" | "Library")) => ability["from"] = json!(zone),
        Some(other) => return unmapped(format!("key:Static.EffectZone={other}")),
    }
    if p.get("CharacteristicDefining") == Some("True") {
        // Power and toughness, colours, types and subtypes are defined this way, always and never under a condition.
        let defines = |modification: &Value| {
            ["SetPT", "SetColors", "AddColors", "AddType", "AddSubtype"]
                .iter()
                .any(|key| modification.get(key).is_some())
                || modification == "AddAllCreatureTypes"
        };
        // "~ has flash as long as ...": Forge marks the line defining so it works in the hand; the rule is a static from the hand
        // whose condition the caller adds.
        let flash =
            |modification: &Value| modification.get("AddKeyword").is_some_and(|k| k == "Flash");
        if ability.get("from").is_none() && mods.iter().all(flash) {
            ability["from"] = json!("Hand");
            ability["affected"] = json!({"Each": [{"In": "Hand"}, "This"]});
            let ability = json!({ "Static": ability });
            return Ok(ability);
        }
        if !mods.iter().all(defines) || ability.get("condition").is_some() {
            return unmapped("key:Static.Continuous.defining-other-than-stats");
        }
        ability["defining"] = json!(true);
    }
    let ability = json!({ "Static": ability });
    let mut all = vec![ability];
    all.extend(rule);
    all.extend(replacements);
    Ok(match all.len() {
        1 => all.remove(0),
        _ => Value::Array(all),
    })
}

/// The replacements of the prevention keywords a continuous line gives: the permanent with the line prevents the damage
/// dealt to and by the objects it affects (CR 615). A line with a refinement, from another zone or for players stays a gap.
fn prevented_replacements(
    p: &Params,
    affected: &Value,
    refined: bool,
    prevented: &[Prevention],
) -> Tr<Vec<Value>> {
    if prevented.is_empty() {
        return Ok(Vec::new());
    }
    if refined
        || !matches!(p.get("EffectZone"), None | Some("Battlefield"))
        || p.has("CharacteristicDefining")
        || affected.is_string() && affected != "Attached" && affected != "This"
    {
        return unmapped("key:Static.Continuous.prevention-shape");
    }
    // Damage dealt to and dealt by the object is one clause the two replacements would split.
    if prevented.iter().any(|found| found.to && found.by) {
        return unmapped("key:Static.Continuous.prevention-to-and-by");
    }
    Ok(prevented
        .iter()
        .flat_map(|found| found.events_of(affected))
        .map(|when| json!({"Replacement": {"when": when, "by": "Prevent"}}))
        .collect())
}

/// The combat rule a hidden keyword in words stands for (`MustBeBlocked`, `CantAttackAlone`).
fn combat_quirk(word: &str) -> Option<Value> {
    Some(match word {
        "CARDNAME can't attack alone" => json!("CantAttackAlone"),
        "CARDNAME can't block alone" => json!("CantBlockAlone"),
        "CARDNAME must be blocked if able" => json!({"MustBeBlocked": "AtLeastOne"}),
        "All creatures able to block CARDNAME do so" => json!({"MustBeBlocked": "Every"}),
        _ => return None,
    })
}

/// `CantHaveKeyword$` with the same keywords in `RemoveKeyword$`: "lose trample and can't have or gain trample", so each
/// `RemoveKeyword` of the line becomes a `LockKeyword`. A keyword it can't have but does not lose stays a gap.
fn locked(mods: &mut [Value], removed: Option<&str>, words: &str) -> Tr<()> {
    let sorted = |text: &str| {
        let mut list: Vec<String> = text.split('&').map(|word| word.trim().to_owned()).collect();
        list.sort();
        list
    };
    if removed.map(sorted) != Some(sorted(words)) {
        return unmapped("key:Static.Continuous.CantHaveKeyword-without-RemoveKeyword");
    }
    for modification in mods.iter_mut() {
        if let Some(keyword) = modification.get("RemoveKeyword").cloned() {
            *modification = json!({ "LockKeyword": keyword });
        }
    }
    Ok(())
}

/// The five basic land types in the order the rules list them: `AllBasicLandType` adds each.
const BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// `AddType$ Artifact & Zombie`: the card types and subtypes a static line adds; `AllBasicLandType` is the five basic
/// land types ("every basic land type in addition to its other types").
fn added_types(ctx: &Ctx, text: &str, replacing: bool) -> Tr<Vec<Value>> {
    let (mut mods, mut subtypes) = (Vec::new(), Vec::new());
    for word in text.split('&').map(str::trim) {
        if word == "AllBasicLandType" && !replacing {
            mods.extend(BASIC_LAND_TYPES.map(|name| json!({ "AddSubtype": name })));
        } else if word == "AllNonBasicLandType" && !replacing {
            let others = mtg_core::card::LAND_TYPES
                .iter()
                .filter(|name| !BASIC_LAND_TYPES.contains(name));
            mods.extend(others.map(|name| json!({ "AddSubtype": name })));
        } else if word == "ChosenType"
            && !replacing
            && (ctx.memory.entered.subtype || ctx.memory.entered.land_type)
        {
            // The creature type the card's controller chose as it entered.
            mods.push(json!("AddChosenSubtype"));
        } else if super::ctx::CARD_TYPES.contains(&word) {
            mods.push(json!({"AddType": word}));
        } else if matches!(word, "Legendary" | "Snow") && !replacing {
            // "Enchanted permanent is legendary", "Enchanted land is snow" (CR 205.4).
            mods.push(json!({"AddSupertype": word}));
        } else if ctx.world.subtypes.contains(word) {
            subtypes.push(word);
        } else {
            return unmapped(format!("key:Static.Continuous.AddType={word}"));
        }
    }
    // "Is a Spirit" with `RemoveCreatureTypes$` replaces the creature types; without it the subtypes join them.
    if replacing {
        mods.push(json!({"SetCreatureTypes": subtypes}));
    } else {
        mods.extend(subtypes.iter().map(|name| json!({"AddSubtype": name})));
    }
    Ok(mods)
}

/// `SetColor$`: the colours the objects become; `Colorless` and `All` are the empty and the full set. A chosen colour is a gap.
fn color_set(text: &str) -> Tr<Vec<&str>> {
    const COLORS: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];
    match text {
        "Colorless" => Ok(Vec::new()),
        "All" => Ok(COLORS.to_vec()),
        list => list
            .split(',')
            .map(|word| {
                COLORS
                    .iter()
                    .copied()
                    .find(|color| *color == word)
                    .map_or_else(
                        || unmapped(format!("key:Static.Continuous.SetColor={word}")),
                        Ok,
                    )
            })
            .collect(),
    }
}

/// `AddAbility$` and `AddTrigger$`: the named parts, translated, as abilities the affected objects gain.
pub(super) fn granted(ctx: &mut Ctx, names: &str, trigger: bool) -> Tr<Vec<Value>> {
    let before = std::mem::replace(&mut ctx.granted, true);
    let mods = granted_parts(ctx, names, trigger);
    ctx.granted = before;
    mods
}

fn granted_parts(ctx: &mut Ctx, names: &str, trigger: bool) -> Tr<Vec<Value>> {
    let mut mods = Vec::new();
    for name in names.split('&').map(str::trim) {
        let Some(text) = ctx.svar(name) else {
            return unmapped("key:Static.Continuous.AddAbility-not-a-part");
        };
        let abilities = if trigger {
            vec![super::triggers::triggered(ctx, text)?]
        } else {
            super::ability::ability_line(ctx, text)?
        };
        mods.extend(abilities.into_iter().map(|a| json!({"GrantAbility": a})));
    }
    Ok(mods)
}

/// `CantAttack`, `CantBlock` of the cards named by `ValidCard$`.
fn restriction(ctx: &Ctx, p: &Params, modifications: &[&str]) -> Tr<Value> {
    keys(p, modifications[0], &["ValidCard", "Target"])?;
    let affected = affected_valid(ctx, p.get("ValidCard").unwrap_or_default())?;
    if let Some(target) = p.get("Target") {
        // "Can't attack you" keeps the players and planeswalkers it protects apart.
        let attacked = match target {
            "You" => "Player",
            "Planeswalker.YouCtrl" => "Planeswalkers",
            "You,Planeswalker.YouCtrl" => "Both",
            _ => return unmapped(format!("key:Static.CantAttack.Target={target}")),
        };
        if modifications != ["CantAttack"] {
            return unmapped("key:Static.CantBlock.Target");
        }
        return Ok(
            json!({"Static": {"affected": affected, "mods": [{"CantAttackYou": attacked}]}}),
        );
    }
    Ok(json!({"Static": {"affected": affected, "mods": modifications}}))
}

/// `CantBlockBy`: the attacker named by `ValidAttacker$` is not blocked by the blockers of `ValidBlocker$`, or a blocker
/// that is the card itself blocks only attackers that are not excluded.
fn cant_block_by(ctx: &Ctx, p: &Params) -> Tr<Value> {
    keys(
        p,
        "CantBlockBy",
        &["ValidAttacker", "ValidBlocker", "ValidDefender"],
    )?;
    let attacker = p.get("ValidAttacker").unwrap_or_default();
    let blocker = p.get("ValidBlocker");
    if let Some(defender) = p.get("ValidDefender") {
        return defender_counters(attacker, blocker, defender);
    }
    match (attacker, blocker) {
        ("Creature.Self" | "Card.Self", None) => {
            Ok(json!({"Static": {"affected": "This", "mods": ["CantBeBlocked"]}}))
        }
        ("Creature.Self" | "Card.Self", Some(valid)) => Ok(json!({"Static": {
            "affected": "This",
            "mods": [{"CantBeBlockedBy": selector_any(ctx, valid)?}],
        }})),
        (valid, Some("Creature.Self" | "Card.Self")) => {
            let mut only = selector_any(ctx, valid)?;
            if !only.iter().any(|pred| pred.get("Not").is_some()) {
                // "Can't block X" is "blocks only what is not X"; not (a and b) is (not a) or (not b).
                let negated: Vec<Value> = only.iter().map(|pred| json!({"Not": pred})).collect();
                let outside = match negated.as_slice() {
                    [single] => single.clone(),
                    _ => json!({"AnyOf": negated}),
                };
                return Ok(
                    json!({"Static": {"affected": "This", "mods": [{"CanBlockOnly": [outside]}]}}),
                );
            }
            let (Some(at), 1) = (
                only.iter().position(|pred| pred.get("Not").is_some()),
                only.iter().filter(|pred| pred.get("Not").is_some()).count(),
            ) else {
                return unmapped("static:CantBlockBy-shape");
            };
            // "Can't block X and not Y" is "blocks only Y" for an attacker that is a creature; any other filter would be lost.
            if only
                .iter()
                .enumerate()
                .any(|(i, pred)| i != at && *pred != json!({"Type": "Creature"}))
            {
                return unmapped("static:CantBlockBy-extra-filter");
            }
            let inner = only.remove(at)["Not"].clone();
            only.push(inner);
            Ok(json!({"Static": {"affected": "This", "mods": [{"CanBlockOnly": only}]}}))
        }
        // A bestowed creature and what it enchants: the card's own rule and the one the Aura gives.
        ("Creature.Self,Creature.EnchantedBy", None) => Ok(json!([
            {"Static": {"affected": "This", "mods": ["CantBeBlocked"]}},
            {"Static": {"affected": "Attached", "mods": ["CantBeBlocked"]}},
        ])),
        (valid, None) => Ok(json!({"Static": {
            "affected": affected_valid(ctx, valid)?,
            "mods": ["CantBeBlocked"],
        }})),
        (valid, Some(blockers)) => Ok(json!({"Static": {
            "affected": affected_valid(ctx, valid)?,
            "mods": [{"CantBeBlockedBy": selector_any(ctx, blockers)?}],
        }})),
    }
}

/// `ValidDefender$ Player.Condition Counters.RAD`: the card can't be blocked while the defending player has a counter of
/// that kind; any other defender filter would be lost.
fn defender_counters(attacker: &str, blocker: Option<&str>, defender: &str) -> Tr<Value> {
    let kind = defender
        .strip_prefix("Player.Condition Counters.")
        .and_then(super::amount::counter_kind);
    let (true, true, Some(kind)) = (
        matches!(attacker, "Creature.Self" | "Card.Self"),
        blocker.is_none(),
        kind,
    ) else {
        return unmapped("key:Static.CantBlockBy.ValidDefender");
    };
    Ok(json!({"Static": {
        "affected": "This",
        "mods": ["CantBeBlocked"],
        "condition": {"Compare": {
            "left": {"Counters": {"on": "Defending", "counter": kind}},
            "op": "Ge",
            "right": 1,
        }},
    }}))
}

/// `MustAttack` and `MustBlock`: the creatures `ValidCreature$` names attack or block each combat if able.
fn must_act(ctx: &Ctx, p: &Params, rule: &str) -> Tr<Value> {
    keys(p, rule, &["ValidCreature"])?;
    let who = match p.get("ValidCreature").unwrap_or_default() {
        "Card.Self" | "Creature.Self" => json!("This"),
        "Creature.EnchantedBy" => json!("Attached"),
        valid => json!({"Each": selector_any(ctx, valid)?}),
    };
    Ok(json!({"Rule": {"rule": {rule: who}}}))
}

/// The kind of activated ability a `ReduceCost` or `RaiseCost` line changes the cost of, `None` for the cost of a spell.
fn activation_kind(p: &Params) -> Tr<Option<&'static str>> {
    let spell = p.get("ValidSpell");
    if p.get("Type") == Some("Ability") {
        return match spell {
            // "Activated abilities" are mana abilities too (CR 605.1a); Forge names the others `Activated.!ManaAbility`.
            None => Ok(Some("Every")),
            Some("Activated.!ManaAbility") => Ok(Some("Any")),
            Some(other) => unmapped(format!("key:Static.CostModifier.ValidSpell={other}")),
        };
    }
    match spell {
        None | Some("Spell.Bargain" | "Spell") => Ok(None),
        Some(_) if spell_kinds(p).is_some() => Ok(None),
        Some("Activated.Loyalty") => Ok(Some("Loyalty")),
        Some("Activated.Equip") => Ok(Some("Equip")),
        Some("Activated.Cycling") => Ok(Some("Cycling")),
        Some("Activated.!ManaAbility") => Ok(Some("Any")),
        Some(other) => unmapped(format!("key:Static.CostModifier.ValidSpell={other}")),
    }
}

/// The card types a `ValidSpell$ Spell.Instant,Spell.Sorcery` of "the first instant or sorcery spell you cast each turn"
/// names, as a valid-string; `None` for any other spell word.
fn spell_kinds(p: &Params) -> Option<String> {
    const TYPES: [&str; 7] = [
        "Instant",
        "Sorcery",
        "Creature",
        "Artifact",
        "Enchantment",
        "Planeswalker",
        "Land",
    ];
    if p.get("OnlyFirstSpell") != Some("True") || p.has("ValidCard") {
        return None;
    }
    let words: Vec<&str> = p
        .get("ValidSpell")?
        .split(',')
        .map(|word| word.strip_prefix("Spell.").unwrap_or("?"))
        .collect();
    words
        .iter()
        .all(|word| TYPES.contains(word))
        .then(|| words.join(","))
}

/// The keys a `ReduceCost` or `RaiseCost` line may have.
const COST_MODIFIER: [&str; 19] = [
    "IgnoreGeneric",
    "ValidCard",
    "ValidTarget",
    "ValidSpell",
    "Color",
    "Type",
    "Activator",
    "Amount",
    "EffectZone",
    "AffectedZone",
    "MinMana",
    "Relative",
    "OnlyFirstSpell",
    "Condition",
    "Cost",
    "Phases",
    "PlayerTurn",
    "CheckSVar",
    "SVarCompare",
];

/// `ReduceCost` and `RaiseCost` of spells and of activated abilities.
fn cost_modifier(ctx: &Ctx, p: &Params, change: &str) -> Tr<Value> {
    keys(p, "CostModifier", &COST_MODIFIER)?;
    if ctx.ep30_paid.is_some()
        && p.get("Mode") == Some("RaiseCost")
        && p.get("Description")
            .is_some_and(|text| text.contains("any number of"))
    {
        return super::ep30_paid::ep30_repeatable_cost(ctx, p);
    }
    let (mana_cost, life) = match cost_key(ctx, p, change)? {
        CostKey::Own(ability) => return Ok(ability),
        CostKey::Mana(mana) => (Some(mana), None),
        CostKey::Life(life) => (Some("0"), Some(life)),
        CostKey::None => (None, None),
    };
    if p.get("ValidSpell") == Some("Spell,Activated.!ManaAbility") && !p.has("Type") {
        // "Spells your opponents cast cost {1} more to cast and abilities your opponents activate cost {1} more to
        // activate unless they're mana abilities": one change of spells and one of abilities.
        let rest = p.without(&["ValidSpell"]);
        let ability = rest.clone().with("ValidSpell", "Activated.!ManaAbility");
        return Ok(json!([
            cost_modifier(ctx, &rest.with("Type", "Spell"), change)?,
            cost_modifier(ctx, &ability.with("Type", "Ability"), change)?,
        ]));
    }
    let activating = activation_kind(p)?;
    // `ValidSpell$ Spell` without `Type$` names spells too.
    let spells = p.get("Type") == Some("Spell") || p.get("ValidSpell") == Some("Spell");
    if activating.is_none() && !spells {
        return unmapped("static:CostModifier-Type");
    }
    if !matches!(p.get("AffectedZone"), None | Some("Battlefield")) {
        return unmapped("key:Static.CostModifier.AffectedZone");
    }
    // A spell's own cost applies in hand and on the stack; any other line works on the battlefield.
    match (p.get("EffectZone"), p.get("ValidCard")) {
        (None | Some("Battlefield"), _) | (Some(_), Some("Card.Self")) => {}
        _ => return unmapped("key:Static.CostModifier.EffectZone"),
    }
    // "Equip abilities you activate that target this creature": the ability's targets, not its source's.
    let ability_targets = match p.get("ValidTarget") {
        Some(target) if activating.is_some() => Some(selector_any(ctx, target)?),
        _ => None,
    };
    let kind = spell_kinds(p);
    let mut applies = match p.get("ValidCard").or(kind.as_deref()).unwrap_or("Card") {
        "Card.Self" => {
            if p.has("Activator") && activating.is_none() {
                return unmapped("static:CostModifier-self-with-Activator");
            }
            vec![json!("This")]
        }
        valid => {
            let mut selector = if activating.is_some() {
                Vec::new()
            } else {
                vec![json!("Spell")]
            };
            if valid != "Card" || activating.is_none() {
                selector.extend(selector_any(ctx, valid)?);
            }
            match p.get("Activator") {
                // Any player's spells.
                None | Some("Player") => {}
                Some("You") => selector.push(json!({"ControlledBy": "You"})),
                Some("Player.EnchantedBy") => {
                    selector.push(json!({"ControlledBy": "AttachedPlayer"}));
                }
                // "Except during its controller's turn": a spell its caster casts on another player's turn.
                Some("Player.NonActive") => {
                    selector.push(json!({"Not": {"ControlledBy": "ActivePlayer"}}));
                }
                Some("Player.Opponent" | "Opponent") => {
                    selector.push(json!({"ControlledBy": "Opponents"}));
                }
                Some(other) => return unmapped(format!("static:CostModifier-Activator={other}")),
            }
            selector
        }
    };
    if let Some(target) = p.get("ValidTarget").filter(|_| activating.is_none()) {
        // "Spells that target a tapped creature": the cost is judged with the targets the spell has announced.
        applies.push(json!({"Targeting": selector_any(ctx, target)?}));
    }
    let mut conditions = cost_conditions(ctx, p, activating.is_some())?;
    let mut built = modifier(ctx, p, change, &applies, mana_cost)?;
    if let Some(kind) = activating {
        built["CostModifier"]["activating"] = json!(kind);
    }
    if let Some(life) = life {
        built["CostModifier"]["life"] = json!(life);
    }
    if let Some(targets) = ability_targets {
        built["CostModifier"]["targeting"] = json!(targets);
    }
    match conditions.len() {
        0 => {}
        1 => built["CostModifier"]["condition"] = conditions.remove(0),
        _ => built["CostModifier"]["condition"] = json!({"All": conditions}),
    }
    if let Some(least) = least_mana(p)? {
        built["CostModifier"]["least"] = json!(least);
    }
    Ok(built)
}

/// The conditions a cost modifier carries: bargain, a named condition and the first spell of a kind.
fn cost_conditions(ctx: &Ctx, p: &Params, activating: bool) -> Tr<Vec<Value>> {
    let mut conditions = Vec::new();
    if p.get("ValidSpell") == Some("Spell.Bargain") {
        // "Costs less if it is bargained": the spell reads what it announced.
        if p.get("ValidCard") != Some("Card.Self") {
            return unmapped("key:Static.CostModifier.ValidSpell=Spell.Bargain");
        }
        conditions.push(json!("AdditionalCostPaid"));
    }
    if let Some(name) = p.get("Condition") {
        conditions.push(super::condition::named(name)?);
    }
    match p.get("PlayerTurn") {
        None => {}
        Some("You") => conditions.push(json!("YourTurn")),
        Some(other) => return unmapped(format!("key:Static.CostModifier.PlayerTurn={other}")),
    }
    if let Some(phases) = p.get("Phases") {
        conditions.push(super::header::in_phases(phases)?);
    }
    conditions.extend(super::condition::check_svar(ctx, p)?);
    if p.get("OnlyFirstSpell") == Some("True") {
        // "The first spell of that kind you cast each turn": none of that kind was cast before.
        let kind = spell_kinds(p);
        let valid = p.get("ValidCard").or(kind.as_deref());
        if activating || valid.is_none() || p.get("Activator") != Some("You") {
            return unmapped("key:Static.CostModifier.OnlyFirstSpell-shape");
        }
        let filter = selector_any(ctx, valid.unwrap_or_default())?;
        conditions.push(json!({"Compare": {
            "left": {"Tally": {"event": "SpellCast", "who": "You", "filter": filter}},
            "op": "Eq", "right": 0}}));
    } else if p.has("OnlyFirstSpell") {
        return unmapped("key:Static.CostModifier.OnlyFirstSpell-value");
    }
    Ok(conditions)
}

/// `MinMana$`: the least mana a reduction leaves.
fn least_mana(p: &Params) -> Tr<Option<u32>> {
    match p.get("MinMana").map(str::parse::<u32>) {
        None => Ok(None),
        Some(Ok(least)) => Ok(Some(least)),
        Some(Err(_)) => unmapped("key:Static.CostModifier.MinMana-not-a-number"),
    }
}

/// What `Cost$` of a cost modifier line is.
enum CostKey<'a> {
    /// The line has none.
    None,
    /// Mana: the same as `Amount$` of an increase.
    Mana(&'a str),
    /// The spell's own additional cost, as the ability that states it.
    Own(Value),
    /// Life paid besides the mana by the spells of other cards ("cost an additional 3 life to cast").
    Life(u32),
}

/// The life of `Cost$ PayLife<N>` on an increase of spells that is not the spell's own cost and counts no amount.
fn ep25_life(p: &Params, change: &str, text: &str) -> Option<u32> {
    let life = text
        .strip_prefix("PayLife<")?
        .strip_suffix('>')?
        .parse()
        .ok()?;
    let spells = p.get("Type") == Some("Spell") && !p.has("ValidSpell");
    (change == "Increase" && spells && p.get("ValidCard") != Some("Card.Self") && !p.has("Amount"))
        .then_some(life)
        .filter(|life| *life > 0)
}

/// Reads `Cost$` of a cost modifier line: mana of an increase, or the spell's own additional cost.
fn cost_key<'a>(ctx: &Ctx, p: &'a Params, change: &str) -> Tr<CostKey<'a>> {
    let Some(text) = p.get("Cost") else {
        return Ok(CostKey::None);
    };
    if let Some(life) = ep25_life(p, change, text) {
        return Ok(CostKey::Life(life));
    }
    if !super::cost::parts(text)
        .iter()
        .all(|word| super::cost::is_mana(word))
    {
        return additional_cost_line(ctx, p, change).map(CostKey::Own);
    }
    if change != "Increase" || p.has("Amount") {
        return unmapped("key:Static.CostModifier.Cost-with-Amount");
    }
    Ok(CostKey::Mana(text))
}

/// "As an additional cost to cast this spell, ...": a `RaiseCost` of the spell itself by a cost that is not mana. A cost the
/// caster may pay or skip is not this, and neither is a cost of other spells.
fn additional_cost_line(ctx: &Ctx, p: &Params, change: &str) -> Tr<Value> {
    let own = p.get("ValidCard") == Some("Card.Self")
        && matches!(p.get("Activator"), None | Some("You"))
        && p.get("Type") == Some("Spell")
        && change == "Increase"
        && ![
            "Amount",
            "ValidTarget",
            "ValidSpell",
            "Condition",
            "Relative",
            "MinMana",
            "Color",
        ]
        .iter()
        .any(|key| p.has(key))
        && matches!(p.get("EffectZone"), None | Some("All"))
        && p.get("AffectedZone").is_none();
    let optional = p
        .get("Description")
        .is_some_and(|text| text.contains("you may"));
    if !own || optional {
        return unmapped("key:Static.CostModifier.Cost");
    }
    match super::ability::additional_cost(ctx, p.get("Cost").unwrap_or_default())? {
        Some(ability) => Ok(ability),
        None => unmapped("key:Static.CostModifier.Cost"),
    }
}

/// The `CostModifier` ability for the amount of mana a line changes by.
fn modifier(
    ctx: &Ctx,
    p: &Params,
    change: &str,
    applies: &[Value],
    mana_cost: Option<&str>,
) -> Tr<Value> {
    let amount = mana_cost.or(p.get("Amount")).unwrap_or_default();
    // `Color$` names the one colour whose symbols the change adds or removes, `Amount$` how many.
    // "{U} (or {1}) less" takes a coloured symbol when the cost has one and generic mana when it has not, which a
    // reduction of one symbol does not say.
    if p.has("Color") && ctx.oracle.contains("(or {1})") {
        return unmapped("key:Static.CostModifier.Color-or-generic");
    }
    // "This effect reduces only the amount of colored mana you pay": a reduction of its own kind; any other takes generic
    // mana once the cost has no symbol of the colour left.
    let change = match p.get("IgnoreGeneric") {
        None => change,
        Some("True") if change == "Reduce" && p.has("Color") => "ReduceColored",
        Some(_) => return unmapped("key:Static.CostModifier.IgnoreGeneric"),
    };
    let symbol = match p.get("Color") {
        None => "{1}".to_owned(),
        Some(color @ ("W" | "U" | "B" | "R" | "G")) => format!("{{{color}}}"),
        // A printed mana cost ("{2}{U}{U} less"): the words are the whole amount, taken once.
        Some(words) if amount == "1" && words.contains(' ') => {
            let Value::String(mana) = cost(ctx, words)? else {
                return unmapped("key:Static.CostModifier.Color-mana");
            };
            return Ok(
                json!({"CostModifier": {"applies_to": applies, "change": change, "mana": mana}}),
            );
        }
        Some(other) => return unmapped(format!("key:Static.CostModifier.Color={other}")),
    };
    // A number or coloured symbols are the mana; a count (an `SVar`) is how many times {1} applies.
    if ctx.svar(amount).is_some() || amount.starts_with("Count$") {
        // `Relative$ True` marks the amount as a count of times, which is what `per` says.
        if p.get("Relative").is_some_and(|word| word != "True") {
            return unmapped("key:Static.CostModifier.Relative");
        }
        super::fix26_printed::relative_count(p, ctx.svar(amount))?;
        let per = super::amount::amount(ctx, amount)?;
        return Ok(
            json!({"CostModifier": {"applies_to": applies, "change": change, "mana": symbol, "per": per}}),
        );
    }
    if p.get("Relative").is_some() {
        return unmapped("key:Static.CostModifier.Relative-with-a-number");
    }
    if p.has("Color") {
        let Ok(count) = amount.parse::<usize>() else {
            return unmapped("key:Static.CostModifier.Color-with-Amount");
        };
        return Ok(
            json!({"CostModifier": {"applies_to": applies, "change": change, "mana": symbol.repeat(count)}}),
        );
    }
    let Value::String(mana) = cost(ctx, amount)? else {
        return unmapped("static:CostModifier-Amount");
    };
    if mana.contains('X') {
        return unmapped("static:CostModifier-X");
    }
    Ok(json!({"CostModifier": {"applies_to": applies, "change": change, "mana": mana}}))
}

/// A characteristic-defining line that sets only one of power and toughness (`*/4` and `SetPower$ X`): the other half is the
/// number the card prints. Any other line with one half would lose the half it leaves, so it stays a gap.
fn half_stats(
    ctx: &Ctx,
    p: &Params,
    power: Option<&str>,
    toughness: Option<&str>,
) -> Tr<(Value, Value)> {
    let gap = || unmapped("key:Static.Continuous.half-SetPT");
    let (Some(printed), Some("True")) = (ctx.pt, p.get("CharacteristicDefining")) else {
        return gap();
    };
    let Some((left, right)) = printed.split_once('/') else {
        return gap();
    };
    let fixed = |text: &str| text.parse::<u32>().ok().map(|n| json!(n));
    // `1+*` prints the number the count adds (`Count$... /Plus.1`): the count is the whole half.
    let star = |text: &str, set: &str| {
        text == "*"
            || text.strip_suffix("+*").is_some_and(|n| {
                n.parse::<u32>().is_ok()
                    && ctx
                        .svar(set)
                        .is_some_and(|count| count.ends_with(&format!("/Plus.{n}")))
            })
    };
    match (power, toughness) {
        (Some(set), None) if star(left, set) => {
            let Some(other) = fixed(right) else {
                return gap();
            };
            Ok((amount(ctx, set)?, other))
        }
        (None, Some(set)) if star(right, set) => {
            let Some(other) = fixed(left) else {
                return gap();
            };
            Ok((other, amount(ctx, set)?))
        }
        _ => gap(),
    }
}

/// Whether an ability's `from` is the battlefield, the zone a permanent's granted ability works from.
fn on_battlefield(inner: &Value) -> bool {
    inner
        .get("from")
        .is_none_or(|from| from.as_str() == Some("Battlefield"))
}

/// Whether a translated static line is a rule of the game or a cost modifier a permanent can be given (CR 613.1f): one
/// that works from the battlefield, and a cost modifier about other spells than the one it is on.
pub(super) fn grantable_rule(ability: &Value) -> bool {
    if let Some(rule) = ability.get("Rule") {
        return on_battlefield(rule);
    }
    ability.get("CostModifier").is_some_and(|modifier| {
        !modifier
            .get("applies_to")
            .is_some_and(|applies| applies.to_string().contains("\"This\""))
    })
}

/// A replacement part (`AddReplacementEffect$`, an animation's `Replacements$`) as the abilities the affected objects
/// gain: each works from the battlefield and replaces something other than the object's own entering, which is over
/// for an object already in play.
pub(super) fn given_replacement(ctx: &mut Ctx, text: &str) -> Tr<Vec<Value>> {
    let mut given = Vec::new();
    for ability in super::replacements::replacement_lines(ctx, text)? {
        // "You can't lose the game" reads as a rule of the game.
        if grantable_rule(&ability) {
            given.push(ability);
            continue;
        }
        let Some(inner) = ability.get("Replacement") else {
            return unmapped("key:GrantReplacement-kind");
        };
        if !on_battlefield(inner) {
            return unmapped("key:GrantReplacement-zone");
        }
        if inner
            .get("when")
            .and_then(|when| when.get("Enters"))
            .is_some()
        {
            return unmapped("key:GrantReplacement-enters");
        }
        given.push(ability);
    }
    Ok(given)
}

/// `AddStaticAbility$`: the named `S:` parts as abilities the affected objects gain: a rule of the game, a cost modifier,
/// or a static ability that gives nothing in turn.
pub(super) fn granted_statics(ctx: &mut Ctx, names: &str) -> Tr<Vec<Value>> {
    let mut mods = Vec::new();
    for name in names.split('&').map(str::trim) {
        let Some(text) = ctx.svar(name) else {
            return unmapped("key:Static.Continuous.AddStaticAbility-not-a-part");
        };
        // A granted static grants nothing in turn; reading it first also stops a part that names itself.
        if text.contains("AddStaticAbility")
            || text.contains("AddAbility")
            || text.contains("AddTrigger")
        {
            return unmapped("key:Static.Continuous.AddStaticAbility-shape");
        }
        let ability = static_line(ctx, text)?;
        if grantable_rule(&ability) {
            mods.push(json!({"GrantAbility": ability}));
            continue;
        }
        let Some(inner) = ability.get("Static") else {
            return unmapped("key:Static.Continuous.AddStaticAbility-not-a-static");
        };
        if inner.get("defining").is_some()
            || inner.to_string().contains("\"GrantAbility\"")
            || inner.get("from").is_some()
        {
            return unmapped("key:Static.Continuous.AddStaticAbility-shape");
        }
        mods.push(json!({"GrantAbility": ability}));
    }
    Ok(mods)
}

/// `GainsAbilitiesOf$`: the object has the activated abilities printed on the cards of a valid-string in a graveyard,
/// in exile or on top of a library. A card on the battlefield may have other abilities than it prints, which the node
/// does not read, so that stays a gap.
fn gains_abilities(ctx: &Ctx, p: &Params, valid: &str) -> Tr<Value> {
    if p.has("GainsValidAbilities") {
        return unmapped("key:Static.Continuous.GainsValidAbilities");
    }
    let zone = match p.get("GainsAbilitiesOfZones") {
        Some(zone @ ("Graveyard" | "Exile" | "Library")) => zone,
        Some(other) => {
            return unmapped(format!(
                "key:Static.Continuous.GainsAbilitiesOfZones={other}"
            ));
        }
        None => return unmapped("key:Static.Continuous.GainsAbilitiesOf-battlefield"),
    };
    Ok(json!({"GainAbilitiesOf": {"Each": selector_in(ctx, valid, Some(zone))?}}))
}
