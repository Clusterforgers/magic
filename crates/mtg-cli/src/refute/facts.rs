//! The explicit map: our rules and phase-rs card data read as one set of facts ("draws 2", "until end of turn", "may",
//! "another"), so the two readings of a card can be compared.

use std::collections::BTreeMap;

use serde_json::Value;

/// Facts of a card (`family:key`) with how often each occurs.
pub type Facts = BTreeMap<String, u32>;

/// The card types a fact names.
const TYPES: [&str; 9] = [
    "Creature",
    "Artifact",
    "Enchantment",
    "Land",
    "Instant",
    "Sorcery",
    "Planeswalker",
    "Battle",
    "Kindred",
];
/// The keywords a fact names.
const KEYWORDS: [&str; 18] = [
    "Flying",
    "Trample",
    "Haste",
    "Vigilance",
    "Lifelink",
    "Deathtouch",
    "Menace",
    "Reach",
    "Hexproof",
    "Indestructible",
    "FirstStrike",
    "DoubleStrike",
    "Defender",
    "Flash",
    "Shroud",
    "Fear",
    "Intimidate",
    "Prowess",
];
/// The actions whose amount is a fact.
const COUNTED: [&str; 10] = [
    "draw", "damage", "counter+", "gain", "lose", "mill", "scry", "surveil", "token", "discard",
];
/// The parts of a phase-rs card that carry no rules.
const PRINTED_ONLY: [&str; 5] = [
    "printings",
    "legalities",
    "rulings",
    "description",
    "mana_cost",
];

fn add(facts: &mut Facts, fact: impl Into<String>) {
    *facts.entry(fact.into()).or_default() += 1;
}

/// The name of a node: the string itself, or the first key of an object.
fn node(value: &Value) -> Option<&str> {
    match value {
        Value::String(name) => Some(name),
        Value::Object(map) => map.keys().next().map(String::as_str),
        _ => None,
    }
}

/// The action of one of our effects.
fn our_action(name: &str) -> Option<&'static str> {
    Some(match name {
        "Draw" => "draw",
        "DealDamage" => "damage",
        "PutCounters" => "counter+",
        "Destroy" => "destroy",
        "GainLife" => "gain",
        "LoseLife" => "lose",
        "Sacrifice" | "SacrificeUpTo" => "sac",
        "Search" => "search",
        "Shuffle" => "shuffle",
        "Discard" => "discard",
        "Mill" => "mill",
        "CreateToken" => "token",
        "Attach" => "attach",
        "CopySpell" | "CopyAbility" => "copyspell",
        "RemoveCounters" | "RemoveAllCounters" => "counter-",
        "RollDice" => "die",
        "DelayedTrigger" => "delayed",
        "AddMana" => "mana",
        "AddPhase" => "extraphase",
        other => return shared_action(other),
    })
}

/// The action of a phase-rs effect.
fn phase_action(name: &str) -> Option<&'static str> {
    Some(match name {
        "Draw" => "draw",
        "DealDamage" | "DamageAll" | "DamageEachPlayer" => "damage",
        "PutCounter" | "PutCounterAll" => "counter+",
        "Destroy" | "DestroyAll" => "destroy",
        "GainLife" => "gain",
        "LoseLife" => "lose",
        "Sacrifice" => "sac",
        "SearchLibrary" => "search",
        "Shuffle" => "shuffle",
        "Discard" => "discard",
        "Mill" => "mill",
        "Token" | "CopyTokenOf" | "Investigate" => "token",
        "UntapAll" => "untap",
        "TapAll" => "tap",
        "Attach" => "attach",
        "CopySpell" => "copyspell",
        "RemoveCounter" => "counter-",
        "RollDie" => "die",
        "CreateDelayedTrigger" => "delayed",
        "Mana" => "mana",
        "AdditionalCombatPhase" => "extraphase",
        other => return shared_action(other),
    })
}

/// The actions both card forms name alike.
fn shared_action(name: &str) -> Option<&'static str> {
    Some(match name {
        "Untap" => "untap",
        "Tap" => "tap",
        "Counter" => "counterspell",
        "Transform" => "transform",
        "Scry" => "scry",
        "Surveil" => "surveil",
        "RevealUntil" => "revealuntil",
        "Fight" => "fight",
        "CreateEmblem" => "emblem",
        "Regenerate" => "regen",
        "BecomeCopy" => "becomecopy",
        "FlipCoin" => "coin",
        "Goad" => "goad",
        "Amass" => "amass",
        "Proliferate" => "prolif",
        "ExtraTurn" => "extraturn",
        "Seek" => "seek",
        "Conjure" => "conjure",
        "CastFromZone" => "castfrom",
        "Manifest" => "manifest",
        "PhaseOut" => "phase",
        _ => return None,
    })
}

/// A duration of either card form; none for one that lasts for good.
fn duration(name: &str) -> Option<&'static str> {
    Some(match name {
        "UntilEndOfTurn" => "eot",
        "UntilYourNextTurn" | "UntilNextTurnOf" => "ynt",
        "WhileSourceOnBattlefield"
        | "WhileYouControlSource"
        | "WhileSourceTapped"
        | "UntilHostLeavesPlay" => "while",
        "NextUntapStep" => "untapstep",
        "UntilEndOfYourNextTurn" | "UntilEndOfNextTurnOf" => "eoynt",
        "UntilEndOfCombat" => "eoc",
        _ => return None,
    })
}

/// The event of one of our triggers.
fn our_event(name: &str) -> Option<&'static str> {
    Some(match name {
        "ZoneChange" | "Enters" => "zone",
        "StepBegins" => "step",
        "Attacks"
        | "GroupAttacks"
        | "AttacksAlone"
        | "AttacksPlayer"
        | "PlayerAttacks"
        | "GroupAttacksAt"
        | "Clread17GroupAttacksWalker"
        | "AttacksPlayerOrPlaneswalker" => "attack",
        "SpellCast" => "cast",
        "DealsDamage" | "Damage" => "dmg",
        "BecomesBlocked" | "Blocks" | "Unblocked" => "block",
        "Sacrificed" => "sacd",
        "Drew" | "Draw" => "drawn",
        "BecomesTarget" => "targeted",
        "LifeGained" | "LifeGain" => "gained",
        "Cycled" => "cycled",
        "Tapped" => "tapped",
        "Untapped" => "untapped",
        "Discarded" => "discarded",
        "TappedForMana" => "tapmana",
        "CountersPut" | "Chapter" => "ctr",
        "TurnedFaceUp" => "faceup",
        _ => return None,
    })
}

/// The events of a phase-rs trigger mode.
fn phase_events(name: &str) -> &'static [&'static str] {
    match name {
        "ChangesZone" | "ChangesZoneAll" | "LeavesBattlefield" => &["zone"],
        "Phase" => &["step"],
        "Attacks" | "YouAttack" => &["attack"],
        "SpellCast" | "SpellCastOrCopy" => &["cast"],
        "DamageDone" | "DamageDoneOnceByController" | "DamageReceived" => &["dmg"],
        "CounterAdded" => &["ctr"],
        "EntersOrAttacks" => &["zone", "attack"],
        "AttacksOrBlocks" => &["attack", "block"],
        "Blocks" | "BecomesBlocked" => &["block"],
        "Sacrificed" => &["sacd"],
        "Drawn" => &["drawn"],
        "Taps" => &["tapped"],
        "BecomesTarget" => &["targeted"],
        "LifeGained" => &["gained"],
        "Cycled" => &["cycled"],
        "Discarded" | "DiscardedAll" => &["discarded"],
        "TapsForMana" => &["tapmana"],
        "Untaps" => &["untapped"],
        "TurnFaceUp" => &["faceup"],
        _ => &[],
    }
}

/// The step either card form names, spelled as ours.
fn step(name: &str) -> &str {
    match name {
        "EndStep" => "End",
        "PreCombatMain" | "PrecombatMain" | "FirstMain" => "Main1",
        "PostCombatMain" | "PostcombatMain" | "SecondMain" => "Main2",
        other => other,
    }
}

/// An amount as a fact: the number, one when it is not written, `var` when it is worked out.
fn amount(value: Option<&Value>) -> String {
    match value {
        None => "1".into(),
        Some(Value::Number(number)) => number.to_string(),
        Some(value) if value["type"] == "Fixed" => value["value"].to_string(),
        Some(_) => "var".into(),
    }
}

fn zones(facts: &mut Facts, from: &Value, to: &Value) {
    if to == "Battlefield" {
        add(facts, "zone:in");
    }
    if from == "Battlefield" {
        let to_graveyard = to == "Graveyard";
        add(facts, if to_graveyard { "zone:die" } else { "zone:out" });
    }
}

/// The facts of our rules: `card` is a rules file as JSON.
pub fn ours(card: &Value) -> Facts {
    let mut facts = Facts::new();
    for face in card["faces"].as_array().into_iter().flatten() {
        our_walk(&mut facts, &face["abilities"], "root", "");
    }
    facts
}

fn our_walk(facts: &mut Facts, value: &Value, key: &str, above: &str) {
    if key == "who" && matches!(above, "Tally" | "Tallied") {
        return;
    }
    match value {
        Value::Array(list) => {
            for item in list {
                our_walk(facts, item, key, above);
            }
        }
        Value::String(name) => our_name(facts, name, key),
        Value::Object(map) => {
            for (name, inner) in map {
                if key != "$token" {
                    our_node(facts, name, inner, key);
                }
                let next = match name.as_str() {
                    "token" | "Custom" => "$token",
                    other => other,
                };
                our_walk(facts, inner, next, key);
            }
        }
        _ => {}
    }
}

fn our_name(facts: &mut Facts, name: &str, key: &str) {
    match name {
        "You" if key == "ControlledBy" => add(facts, "ctl:You"),
        "Opponent" | "Opponents" | "EachOpponent" => add(facts, "opp"),
        "Another" | "Other" => add(facts, "another"),
        "EachPlayer" | "AllPlayers" => add(facts, "allp"),
        _ => {}
    }
    if !matches!(key, "cost" | "event")
        && let Some(action) = our_action(name)
    {
        add(facts, format!("act:{action}"));
    }
}

fn our_node(facts: &mut Facts, name: &str, inner: &Value, key: &str) {
    if (inner.is_object() || inner.is_array())
        && !matches!(key, "cost" | "when" | "event")
        && let Some(action) = our_action(name)
    {
        add(facts, format!("act:{action}"));
        if COUNTED.contains(&action) {
            let count = inner.get("amount").or_else(|| inner.get("count"));
            add(facts, format!("amt:{action}={}", amount(count)));
        }
    }
    match name {
        "Move" => add(
            facts,
            format!("to:{}", node(&inner["to"]).unwrap_or("undefined")),
        ),
        "Exile" | "ExileTop" => add(facts, "to:Exile"),
        "targets" => our_targets(facts, inner),
        "duration" => {
            if let Some(lasts) = node(inner).and_then(duration) {
                add(facts, format!("dur:{lasts}"));
            }
        }
        "May" | "MayCast" => add(facts, "may"),
        "optional" if *inner == true => add(facts, "may"),
        "Pay" if !inner["paid"].is_null() || !inner["unpaid"].is_null() => add(facts, "may"),
        "Not" if inner == "This" || !inner["Is"].is_null() => add(facts, "another"),
        "Compare" => {
            if matches!(
                node(&inner["stat"]),
                Some("ManaValue" | "Power" | "Toughness")
            ) {
                add(facts, "cmp");
            }
        }
        "WithCounters" => {
            add(facts, "act:counter+");
            add(
                facts,
                format!("amt:counter+={}", amount(inner.get("count"))),
            );
        }
        "Equip" | "Reconfigure" => add(facts, "act:attach"),
        "if" | "If" | "CastOnly" | "condition" | "only_if" => add(facts, "cond"),
        "when" if !matches!(key, "Shield" | "Replacement") => our_when(facts, inner),
        "cost" if key == "Activated" => our_cost(facts, inner),
        "Type" => {
            if let Some(kind) = inner.as_str().filter(|kind| TYPES.contains(kind)) {
                add(facts, format!("type:{kind}"));
            }
        }
        "AddKeyword" => keyword(facts, inner),
        "PowerCmp" | "Power" | "ManaValue" | "Toughness" => add(facts, "cmp"),
        _ => {}
    }
}

fn keyword(facts: &mut Facts, value: &Value) {
    if let Some(name) = node(value).filter(|name| KEYWORDS.contains(name)) {
        add(facts, format!("kw:{name}"));
    }
}

fn our_targets(facts: &mut Facts, targets: &Value) {
    for target in targets.as_array().into_iter().flatten() {
        add(facts, "tgt");
        let bounds = &target["bounds"];
        if bounds["min"] == 0 || bounds[0] == 0 {
            add(facts, "upto");
        }
    }
}

fn our_when(facts: &mut Facts, when: &Value) {
    let Some(name) = node(when) else { return };
    let inner = &when[name];
    match name {
        "AnyOf" => {
            for event in inner.as_array().into_iter().flatten() {
                our_when(facts, event);
            }
        }
        "Batch" | "Nth" => {
            let event = ["when", "event", "of"]
                .iter()
                .map(|key| &inner[*key])
                .find(|event| !event.is_null())
                .unwrap_or(inner);
            our_when(facts, event);
        }
        _ => {
            let Some(event) = our_event(name) else { return };
            add(facts, format!("evt:{event}"));
            if name == "StepBegins" {
                let named = node(&inner["step"]).unwrap_or("undefined");
                add(facts, format!("step:{}", step(named)));
                if inner["whose"] == "You" {
                    add(facts, "yourstep");
                }
            }
            if name == "ZoneChange" {
                zones(facts, &inner["from"], &inner["to"]);
            }
        }
    }
}

fn our_cost(facts: &mut Facts, cost: &Value) {
    for item in cost.as_array().into_iter().flatten() {
        let named = match node(item) {
            None | Some("Mana") => continue,
            Some("SacrificeSelf") => "Sacrifice",
            Some("DiscardSelf" | "DiscardRandom") => "Discard",
            Some("TapPermanents") => "TapO",
            Some("ExileSelf" | "ExileFromGraveyard") => "Exile",
            Some(other) => other,
        };
        add(facts, format!("cost:{named}"));
    }
}

/// The facts of a card in phase-rs data (its faces), and whether that parser left a part of it unread.
pub fn theirs(cards: &[&Value]) -> (Facts, bool) {
    let mut facts = Facts::new();
    let mut unread = false;
    for card in cards {
        for part in [
            "abilities",
            "triggers",
            "static_abilities",
            "replacements",
            "additional_cost",
        ] {
            phase_walk(&mut facts, &mut unread, &card[part], part);
        }
    }
    (facts, unread)
}

fn phase_walk(facts: &mut Facts, unread: &mut bool, value: &Value, key: &str) {
    match value {
        Value::Array(list) => {
            for item in list {
                phase_walk(facts, unread, item, key);
            }
        }
        Value::Object(map) => {
            let kind = value["type"].as_str().unwrap_or("");
            *unread |= matches!(kind, "Unimplemented" | "Unrecognized")
                || !value["mode"]["Unknown"].is_null();
            phase_node(facts, value, kind, key);
            for (name, inner) in map {
                if !PRINTED_ONLY.contains(&name.as_str()) {
                    phase_walk(facts, unread, inner, name);
                }
            }
        }
        _ => {}
    }
}

fn phase_node(facts: &mut Facts, value: &Value, kind: &str, key: &str) {
    if key == "effect" {
        phase_effect(facts, value, kind);
    }
    let min = &value["multi_target"]["min"];
    if *min == 0 || min["value"] == 0 {
        add(facts, "upto");
    }
    if truthy(&value["optional_targeting"]) {
        add(facts, "upto");
    }
    if let Some(lasts) = node(&value["duration"]).and_then(duration) {
        add(facts, format!("dur:{lasts}"));
    }
    if value["optional"] == true {
        add(facts, "may");
    }
    if truthy(&value["condition"]) {
        add(facts, "cond");
    }
    if truthy(&value["trigger_zones"])
        && let Some(mode) = value["mode"].as_str()
    {
        phase_trigger(facts, value, mode);
    }
    if matches!(key, "cost" | "costs")
        && !matches!(
            kind,
            "" | "Composite" | "Unimplemented" | "Mana" | "Cost" | "Loyalty"
        )
    {
        let named = match kind {
            "TapCreatures" => "TapO",
            "RemoveCounter" => "RemoveCounters",
            other => other,
        };
        add(facts, format!("cost:{named}"));
    }
    phase_filter(facts, value, kind, key);
    if kind == "AddKeyword" {
        keyword(facts, &value["keyword"]);
    }
}

/// Whether a field is there and says yes.
fn truthy(value: &Value) -> bool {
    !(value.is_null() || *value == false || *value == 0 || *value == "")
}

fn phase_effect(facts: &mut Facts, value: &Value, kind: &str) {
    if let Some(action) = phase_action(kind) {
        add(facts, format!("act:{action}"));
        if COUNTED.contains(&action) {
            let count = [&value["amount"], &value["count"]]
                .into_iter()
                .find(|count| !count.is_null());
            add(facts, format!("amt:{action}={}", amount(count)));
        }
    }
    let to = value["destination"].as_str();
    match kind {
        "ChangeZone" | "ChangeZoneAll" => add(facts, format!("to:{}", to.unwrap_or("?"))),
        "Bounce" => add(facts, "to:Hand"),
        "PutAtLibraryPosition" => add(facts, "to:Library"),
        "ExileTop" => add(facts, "to:Exile"),
        "Dig" => {
            if let Some(to) = to {
                add(facts, format!("to:{to}"));
            }
        }
        _ => {}
    }
    if matches!(
        value["target"]["type"].as_str(),
        Some("Typed" | "Or" | "And" | "Any" | "Player")
    ) && !kind.ends_with("All")
        && !kind.starts_with("Token")
        && !kind.starts_with("Generic")
    {
        add(facts, "tgt");
    }
}

fn phase_trigger(facts: &mut Facts, value: &Value, mode: &str) {
    for event in phase_events(mode) {
        add(facts, format!("evt:{event}"));
    }
    match mode {
        "Phase" => {
            let named = value["phase"].as_str().unwrap_or("undefined");
            add(facts, format!("step:{}", step(named)));
            let limit = &value["constraint"];
            if typed(limit) == Some("OnlyDuringYourTurn") {
                add(facts, "yourstep");
            }
        }
        "EntersOrAttacks" => add(facts, "zone:in"),
        "LeavesBattlefield" => add(facts, "zone:out"),
        _ if mode.starts_with("ChangesZone") => {
            zones(facts, &value["origin"], &value["destination"]);
        }
        _ => {}
    }
}

/// The name in `type`, else the name of the node.
fn typed(value: &Value) -> Option<&str> {
    node(match &value["type"] {
        Value::Null => value,
        kind => kind,
    })
}

fn phase_filter(facts: &mut Facts, value: &Value, kind: &str, key: &str) {
    if kind == "Typed" {
        match value["controller"].as_str() {
            Some("You") => add(facts, "ctl:You"),
            Some("Opponent") => add(facts, "opp"),
            _ => {}
        }
        for named in value["type_filters"].as_array().into_iter().flatten() {
            if let Some(named) = named.as_str().filter(|named| TYPES.contains(named)) {
                add(facts, format!("type:{named}"));
            }
        }
        for property in value["properties"].as_array().into_iter().flatten() {
            let named = property["type"].as_str().unwrap_or("");
            if named == "Another" {
                add(facts, "another");
            }
            if ["Cmc", "Power", "Toughness"]
                .iter()
                .any(|stat| named.starts_with(stat))
            {
                add(facts, "cmp");
            }
        }
    }
    if kind == "Opponent" && key != "controller" {
        add(facts, "opp");
    }
    match typed(&value["player_scope"]) {
        Some("Opponent") => add(facts, "opp"),
        Some("All") => add(facts, "allp"),
        _ => {}
    }
    if kind == "DamageEachPlayer" {
        let opponents = typed(&value["player_filter"]) == Some("Opponent");
        add(facts, if opponents { "opp" } else { "allp" });
    }
}

/// One way two readings of a card differ: the fact and how.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Difference {
    /// The fact.
    pub fact: String,
    /// How the readings differ.
    pub how: How,
}

/// How two readings differ on a fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum How {
    /// Only our rules hold it.
    OursOnly,
    /// Only phase-rs holds it.
    PhaseOnly,
    /// Both hold it, ours more often.
    OursMore,
    /// Both hold it, phase-rs more often.
    PhaseMore,
}

impl How {
    /// Whether the difference says something is in our rules that phase-rs lacks.
    pub const fn ours_has_more(self) -> bool {
        matches!(self, Self::OursOnly | Self::OursMore)
    }

    /// The words for a report.
    pub const fn words(self) -> &'static str {
        match self {
            Self::OursOnly => "only in ours",
            Self::PhaseOnly => "only in phase-rs",
            Self::OursMore => "more often in ours",
            Self::PhaseMore => "more often in phase-rs",
        }
    }
}

/// The differences between our facts and those of phase-rs.
pub fn differences(ours: &Facts, theirs: &Facts) -> Vec<Difference> {
    let facts: std::collections::BTreeSet<&String> = ours.keys().chain(theirs.keys()).collect();
    facts
        .into_iter()
        .filter_map(|fact| {
            let how = match (
                ours.get(fact).copied().unwrap_or(0),
                theirs.get(fact).copied().unwrap_or(0),
            ) {
                (_, 0) => How::OursOnly,
                (0, _) => How::PhaseOnly,
                (a, b) if a > b => How::OursMore,
                (a, b) if a < b => How::PhaseMore,
                _ => return None,
            };
            Some(Difference {
                fact: fact.clone(),
                how,
            })
        })
        .collect()
}
