//! Goal: the differences a walk finds that the rules ask for, each with its rule (this is not a test module itself): the
//! kinds an ability's own rules show, then the cards whose reason lies in another ability.

use mtg_cards::ability::Ability;
use serde_json::Value;

/// Whether a value under `value` has the key or is the word `wanted` accepts.
fn any(value: &Value, wanted: &dyn Fn(&str, &Value) -> bool) -> bool {
    match value {
        Value::Object(map) => map
            .iter()
            .any(|(key, inner)| wanted(key, inner) || any(inner, wanted)),
        Value::Array(list) => list.iter().any(|inner| any(inner, wanted)),
        _ => false,
    }
}

/// A count over the battlefield that may take in the source.
fn counts_the_source(key: &str, of: &Value) -> bool {
    let counted = [
        "Count",
        "Greatest",
        "Total",
        "Devotion",
        "Domain",
        "Distinct",
        "Party",
        "MostCommon",
    ];
    let words = of.to_string();
    counted.contains(&key)
        && !words.contains("\"Other\"")
        && !["Graveyard", "Hand", "Library", "Exile"]
            .iter()
            .any(|zone| words.contains(&format!("{{\"In\":\"{zone}\"}}")))
}

/// An effect that changes the source or moves it.
fn acts_on_the_source(key: &str, value: &Value) -> bool {
    let this = |value: &Value| {
        let one = |value: &Value| value == "This";
        one(value) || value.as_array().is_some_and(|list| list.iter().any(one))
    };
    // "This" of a stat or a condition is only read.
    let read = ["of", "subject", "source", "left", "right"];
    key.starts_with(char::is_uppercase)
        && key != "Stat"
        && value.as_object().is_some_and(|fields| {
            fields
                .iter()
                .any(|(field, value)| !read.contains(&field.as_str()) && this(value))
        })
}

/// A duration that ends with the source.
fn lasts_with_the_source(key: &str, value: &Value) -> bool {
    let words = ["WhileSource", "UntilSource", "AsLongAs", "WhileYouControl"];
    let named = |word: &str| words.iter().any(|start| word.starts_with(start));
    named(key) || value.as_str().is_some_and(named)
}

/// What an activated or triggered ability does and the condition it asks again as it resolves, without its event, cost and
/// targets.
fn body(rules: &Ability) -> Value {
    let whole = serde_json::to_value(rules).unwrap();
    let parts = whole.as_object().and_then(|kind| kind.values().next());
    let part = |name: &str| parts.and_then(|parts| parts.get(name)).cloned();
    match (part("effects"), part("if")) {
        (None, _) => whole,
        (effects, condition) => serde_json::json!({ "effects": effects, "if": condition }),
    }
}

/// Why an ability with the rules `rules` may do something else once its source has left; `None` when its rules show no
/// reason.
pub fn reason_to_differ(name: &str, rules: &Ability) -> Option<&'static str> {
    let rules = body(rules);
    if any(&rules, &counts_the_source) {
        return Some("it counts permanents as it resolves, its source among them (CR 608.2h)");
    }
    if any(&rules, &acts_on_the_source) {
        return Some("it changes or moves its source and goes on from there (CR 608.2c, 609.3)");
    }
    if any(&rules, &lasts_with_the_source) {
        return Some("its effect lasts as long as its source is there (CR 611.2b)");
    }
    LEAVES
        .iter()
        .find(|(_, cards)| cards.contains(&name))
        .map(|(rule, _)| *rule)
}

/// Whether the effects of an ability with the rules `rules` read or choose other permanents, or ask for a payment that these
/// would make: what is in play then decides what it does.
pub fn speaks_of_others(rules: &Ability) -> bool {
    let asks = [
        "Type",
        "Subtype",
        "ControlledBy",
        "Each",
        "Count",
        "Greatest",
        "Total",
        "Sacrifice",
        "Pay",
        "Unless",
        "Choose",
        // It grows an Army its controller has (CR 701.47a).
        "Amass",
    ];
    any(&body(rules), &|word, _| asks.contains(&word))
}

/// The cards whose ability differs for a reason its own rules do not show.
const LEAVES: &[(&str, &[&str])] = &[
    (
        "it asks who controls a permanent of its source's name as it resolves (CR 608.2h)",
        &["Bonder's Ornament"],
    ),
    (
        "a static or replacement ability of the source changes the outcome while it is there (CR 611.3a, 614.4)",
        &[
            "Aether Refinery",
            "Anthem of Rakdos",
            "Asmodeus the Archfiend",
            "Curator Beastie",
            "Elspeth, Storm Slayer",
            "Garruk, Veiled Butcher",
            "Inner Demon",
            "Jolene, the Plunder Queen",
            "Leader, Super-Genius",
            "Mist of Stagnation",
            "Ozolith, the Shattered Spire",
            "Solid Ground",
            "The Earth Crystal",
            "The Water Crystal",
            "Toxrill, the Corrosive",
        ],
    ),
    (
        "another ability of the source triggers as it leaves (CR 603.6c)",
        &[
            "Cryogen Relic",
            "Day of the Dragons",
            "Saprazzan Bailiff",
            "Subterranean Shambler",
        ],
    ),
    (
        "the source is a target or a choice of its own ability, and a new object once it left (CR 400.7, 608.2b)",
        &[
            "Angrath, Minotaur Pirate",
            "Capricious Efreet",
            "Doctor Doom, King of Latveria",
            "Eye of Doom",
            "Gruul Ragebeast",
            "Jade Seedstones",
            "Rankle, Master of Pranks",
            "Sophina, Spearsage Deserter",
        ],
    ),
    (
        "\"if ~ is on the battlefield\" is asked again as it resolves (CR 603.4)",
        &["Sidar Jabari of Zhalfir", "Edgar Markov"],
    ),
];

/// The cards whose ability differs once all beside its source is gone, for a reason its own rules do not show.
pub const ALONE: &[(&str, &[&str])] = &[
    (
        "the power it asks of its source counts the others (CR 604.3, 608.2h)",
        &["Jagged-Scar Archers", "Sharpshooter Elf"],
    ),
    (
        "another ability of the source triggers as the others leave (CR 603.6c)",
        &["Aang, Airbending Master"],
    ),
    (
        "how many others there are decides whether its target is still legal (CR 608.2b)",
        &["Unforgiving One"],
    ),
];

/// The cards whose floating mana the offer of plays leaves out: rightly, or as an open item its reason names.
pub const FLOATED: &[(&str, &[&str])] = &[
    (
        "the mana comes at instant speed alone, before the spell is announced, and the hand that holds the spell goes for it (CR 601.2g)",
        &["Diamond Lion", "Lion's Eye Diamond"],
    ),
    (
        "beside it a sorcery can't be cast (CR 101.2)",
        &["Nikya of the Old Ways"],
    ),
    (
        "open, not right (clj4f in docs/cards-backlog.md): a payment uses one ability of a permanent that also taps for mana",
        &[
            "Calciform Pools",
            "Dreadship Reef",
            "Fungal Reaches",
            "Molten Slagheap",
            "Saltcrusted Steppe",
        ],
    ),
];

/// The cards that treat two teammates apart for a reason of their own.
pub const MIXED: &[(&str, &[&str])] = &[];
