//! gn1js3: phrases of one meaning the other writers say another way, each exact for the ability's shape: a stat of the
//! cast spell as "that spell's power", a permanent that entered named by its type ("If it was a Locus or Sphere land"),
//! the top card of another player's library exiled as "exile the top card of that player's library", a counted exile as
//! "exile cards equal to its mana value from the top of target player's library", "outlaws" for outlaw permanents, the
//! subject of two changes said once ("creatures you control gain first strike until end of turn and can't be blocked
//! by creature tokens this turn") and the owner of a card from an opponent's graveyard as "that player".

use crate::compile::read::ability_json::value_of;
use crate::seek::Seek as _;
use serde_json::Value;

use crate::ability::Ability;
use crate::trigger::TriggerPattern;

/// The stats a condition may ask of the cast spell.
const GN1JS3_STATS: [&str; 3] = ["power", "toughness", "mana value"];

/// The permanent types a trigger's object may be named by once it entered.
const GN1JS3_PERMANENTS: [&str; 5] = [
    "land",
    "creature",
    "artifact",
    "enchantment",
    "planeswalker",
];

/// Whether every stat an `If` of the ability asks about is of the object of the trigger.
fn gn1js3_stats_of_event(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().all(|(key, inner)| {
            if key == "Stat" {
                inner.get("of") == Some(&Value::from("Triggering"))
            } else {
                gn1js3_stats_of_event(inner)
            }
        }),
        Value::Array(list) => list.iter().all(gn1js3_stats_of_event),
        _ => true,
    }
}

/// The conditions of the `If` steps of the ability.
fn gn1js3_conditions(ability: &Ability) -> Vec<Value> {
    ability
        .effects()
        .iter()
        .filter_map(|effect| serde_json::to_value(effect).ok())
        .filter_map(|value| {
            value
                .get("If")
                .and_then(|body| body.get("condition"))
                .cloned()
        })
        .collect()
}

/// "If its power is 4 or greater" as "If that spell's power is 4 or greater", of a cast trigger whose conditions ask
/// only about the spell.
fn gn1js3_spell_stat(text: &str) -> Option<String> {
    if !text.contains("If ") {
        return None;
    }
    let mut out = text.to_owned();
    for stat in GN1JS3_STATS {
        for pronoun in ["its", "her", "his"] {
            out = out.swap_all(
                &format!("If {pronoun} {stat} is "),
                &format!("If that spell's {stat} is "),
            );
        }
    }
    (out != text).then_some(out)
}

/// The type a trigger's entering object has, when its event says one: "land" of "Whenever a land you control enters".
fn gn1js3_entered_type(ability: &Ability) -> Option<&'static str> {
    let Ability::Triggered {
        when: TriggerPattern::ZoneChange { what, to, .. },
        ..
    } = ability
    else {
        return None;
    };
    let to = serde_json::to_value(to).ok()?;
    if to != "Battlefield" {
        return None;
    }
    let what = serde_json::to_value(what).ok()?;
    let mut types = what.as_array()?.iter().filter_map(|pred| pred.get("Type"));
    let kind = types.next()?.as_str()?.to_lowercase();
    if types.next().is_some() {
        return None;
    }
    GN1JS3_PERMANENTS.into_iter().find(|known| *known == kind)
}

/// "If it was a Locus or Sphere card" as "If it was a Locus or Sphere land" for a permanent that entered.
fn gn1js3_entered_kind(text: &str, kind: &str) -> Option<String> {
    let mut out = text.to_owned();
    for opening in ["If it was ", "If it's ", "if it was ", "if it's "] {
        let mut rest = out.as_str();
        let mut said = String::with_capacity(out.len());
        while let Some(at) = rest.find(opening) {
            let after = &rest[at + opening.len()..];
            let Some(comma) = after.find([',', '.']) else {
                break;
            };
            let phrase = &after[..comma];
            said.push_str(&rest[..at + opening.len()]);
            match phrase.strip_suffix(" card") {
                Some(head) => {
                    said.push_str(head);
                    said.push(' ');
                    said.push_str(kind);
                }
                None => said.push_str(phrase),
            }
            rest = &after[comma..];
        }
        said.push_str(rest);
        out = said;
    }
    (out != text).then_some(out)
}

/// "that player exiles the top card of their library" as "exile the top card of that player's library".
fn gn1js3_exile_of_player(text: &str) -> Option<String> {
    if !text.contains(" exiles the top card of their library") {
        return None;
    }
    let mut out = text.to_owned();
    for player in ["that player", "its controller"] {
        for (opening, said) in [
            (
                format!(", {player} exiles the top card of their library"),
                ", exile the top card of that player's library",
            ),
            (
                format!(
                    ". {}",
                    capital(&format!("{player} exiles the top card of their library"))
                ),
                ". Exile the top card of that player's library",
            ),
        ] {
            out = out.swap_all(&opening, said);
        }
    }
    (out != text).then_some(out)
}

/// The text with its first letter in upper case.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// "exile the top X cards of target player's library, where X is its mana value." as "exile cards equal to its mana
/// value from the top of target player's library.", when X names nothing else.
fn gn1js3_cards_equal(text: &str) -> Option<String> {
    let start = text.place_of("xile the top X cards of ")?;
    let after = &text[start + "xile the top X cards of ".len()..];
    let (library, rest) = after.cut_once(" library, where X is ")?;
    let end = rest.place_of(". ").unwrap_or(rest.len());
    let amount = rest[..end].trim_end_matches('.');
    let tail = &rest[amount.len()..];
    if amount.contains(" X ") || tail.contains(" X ") || text[..start].contains(" X ") {
        return None;
    }
    Some(format!(
        "{}xile cards equal to {amount} from the top of {library} library{tail}",
        &text[..start]
    ))
}

/// The subject of a second change said again after "and" left out: "creatures you control gain first strike and
/// trample until end of turn and creatures you control can't be blocked by creature tokens this turn".
fn gn1js3_subject_once(text: &str) -> Option<String> {
    let (head, body) = text.cut_once(", ")?;
    let verb = body.place_of(" gain ").or_else(|| body.place_of(" get "))?;
    let subject = &body[..verb];
    if subject.is_empty() || subject.contains(". ") {
        return None;
    }
    let again = format!(" and {subject} ");
    let at = body.place_of(&again)?;
    Some(format!(
        "{head}, {} and {}",
        &body[..at],
        &body[at + again.len()..]
    ))
}

/// Whether the trigger's object is a card of yours in your graveyard or hand: one of yours put into your graveyard, or
/// a card you discarded.
fn gn1js3_your_card(value: &Value) -> bool {
    let when = value.pointer("/Triggered/when");
    let to_graveyard = when
        .and_then(|when| when.get("ZoneChange"))
        .is_some_and(|change| {
            change.get("to") == Some(&Value::from("Graveyard"))
                && change
                    .get("what")
                    .is_some_and(|what| what.to_string().contains("{\"OwnedBy\":\"You\"}"))
        });
    let discarded = when
        .and_then(|when| when.pointer("/Discarded/by"))
        .is_some_and(|by| by == "You");
    to_graveyard || discarded
}

/// Whether a step of the ability moves the object of its trigger.
fn gn1js3_moves_event(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, inner)| {
            (key == "Move" && inner.get("what") == Some(&Value::from("Triggering")))
                || gn1js3_moves_event(inner)
        }),
        Value::Array(list) => list.iter().any(gn1js3_moves_event),
        _ => false,
    }
}

/// "Until end of turn, target creature has base power 1 or it has base toughness 1 until end of turn." said with its
/// subject and duration once: "... has base power 1 or base toughness 1."
fn gn1js3_duration_once(text: &str) -> Option<String> {
    let opening = text.place_of("Until end of turn, ")?;
    let (either, said) = [
        " or base toughness ",
        " or it has base toughness ",
        " or that creature has base toughness ",
    ]
    .into_iter()
    .find_map(|said| text[opening..].find(said).map(|at| (at + opening, said)))?;
    let after = &text[either + said.len()..];
    let (amount, rest) = after.split_once(' ')?;
    let rest = rest.strip_prefix("until end of turn")?;
    Some(format!(
        "{} or base toughness {amount}{rest}",
        &text[..either]
    ))
}

/// A creature type said as a plural noun keeps its capital: "Slivers you control", never "slivers you control".
fn gn1js3_types_capital(text: &str, kinds: &[String]) -> Option<String> {
    let mut out = text.to_owned();
    for kind in kinds {
        let lower = kind.to_lowercase();
        if lower != *kind {
            out = out.swap_all(
                &format!(" {lower}s you control"),
                &format!(" {kind}s you control"),
            );
        }
    }
    (out != text).then_some(out)
}

/// The creature types the ability names.
fn gn1js3_subtypes(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                match (key.as_str(), inner.as_str()) {
                    ("Subtype", Some(kind)) if !out.iter().any(|known| known == kind) => {
                        out.push(kind.to_owned());
                    }
                    _ => gn1js3_subtypes(inner, out),
                }
            }
        }
        Value::Array(list) => list.iter().for_each(|inner| gn1js3_subtypes(inner, out)),
        _ => {}
    }
}

/// Rewrites of one fixed phrase into another that the ability's shape makes the same.
fn gn1js3_swaps(value: &Value, json: &str) -> Vec<(&'static str, &'static str)> {
    let mut swaps = Vec::new();
    let moves_event = gn1js3_moves_event(value);
    if moves_event && gn1js3_your_card(value) {
        // A card of yours returns under your control, and to your hand (CR 110.2a).
        swaps.push((
            " to the battlefield under its owner's control",
            " to the battlefield",
        ));
        if value.pointer("/Triggered/when/Discarded").is_some() {
            const HOME: &str = "return the discarded card from your graveyard to your hand";
            swaps.push(("return that card to its owner's hand", HOME));
            swaps.push(("return that card to her owner's hand", HOME));
            swaps.push(("return that card to his owner's hand", HOME));
        }
    }
    if json.contains("\"whose\":{\"ControllerOf\":\"Attached\"}")
        && json.contains("{\"Tap\":{\"what\":\"Attached\"}}")
    {
        // The trigger names the enchanted creature first; a later step names it again.
        swaps.push(("you tap enchanted creature", "you tap that creature"));
    }
    if json.contains("\"Either\"")
        && json.contains("{\"SetPower\":")
        && json.contains("{\"SetToughness\":")
    {
        swaps.push((" or it has base toughness ", " or base toughness "));
        swaps.push((
            " or that creature has base toughness ",
            " or base toughness ",
        ));
    }
    if json.contains("\"AttackedThisTurn\"") && json.contains("\"Sacrifice\"") {
        swaps.push((
            " if this creature isn't a permanent that attacked this turn",
            " unless it attacked this turn",
        ));
        swaps.push((
            " if ~ isn't a permanent that attacked this turn",
            " unless it attacked this turn",
        ));
    }
    if json.contains("{\"Stat\":{\"of\":\"This\",\"stat\":\"Power\"}}") && json.contains("\"Lt\"") {
        swaps.push((
            " if that creature had power less than ~'s power",
            " if its power is less than ~'s power",
        ));
    }
    swaps
}

/// "It becomes a 0/0 Elemental creature with haste. It's still a land." said in one sentence, "It becomes a 0/0
/// Elemental creature with haste that's still a land.": a lasting change of a land the text named before as "it".
fn gn1js3_still_land(text: &str) -> Option<String> {
    const STILL: &str = ". It's still a land.";
    let at = text.find(STILL)?;
    let start = text[..at].rfind(". ").map_or(0, |dot| dot + 2);
    let sentence = &text[start..at];
    (sentence.starts_with("It becomes ") && !sentence.contains("until end of turn")).then(|| {
        format!(
            "{} that's still a land.{}",
            &text[..at],
            &text[at + STILL.len()..]
        )
    })
}

/// "Activate only as a sorcery." said at the end of the text, where a writer said it before a later sentence.
fn gn1js3_sorcery_last(text: &str) -> Option<String> {
    const SAID: &str = " Activate only as a sorcery.";
    let at = text.find(SAID)?;
    let after = &text[at + SAID.len()..];
    if after.is_empty() || after.contains('\n') || after.contains(SAID) {
        return None;
    }
    Some(format!("{}{after}{SAID}", &text[..at]))
}

/// Adds the phrases of this module the ability's shape allows.
pub(super) fn gn1js3_phrase_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let Some(value) = value_of(ability) else {
        return;
    };
    let json = value.to_string();
    let mut more = Vec::new();
    for (from, to) in gn1js3_swaps(&value, &json) {
        more.extend(
            texts
                .iter()
                .filter(|text| text.contains(from))
                .map(|text| text.replace(from, to)),
        );
    }
    if json.contains("\"Either\"") {
        more.extend(texts.iter().filter_map(|text| gn1js3_duration_once(text)));
    }
    if json.contains("{\"AddType\":\"Creature\"}") {
        more.extend(texts.iter().filter_map(|text| gn1js3_still_land(text)));
    }
    let mut kinds = Vec::new();
    gn1js3_subtypes(&value, &mut kinds);
    if !kinds.is_empty() {
        more.extend(
            texts
                .iter()
                .filter_map(|text| gn1js3_types_capital(text, &kinds)),
        );
    }
    if json.contains("\"timing\":\"Sorcery\"") {
        more.extend(texts.iter().filter_map(|text| gn1js3_sorcery_last(text)));
    }
    let cast = matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::SpellCast { .. },
            ..
        }
    );
    let conditions = gn1js3_conditions(ability);
    if cast && !conditions.is_empty() && conditions.iter().all(gn1js3_stats_of_event) {
        more.extend(texts.iter().filter_map(|text| gn1js3_spell_stat(text)));
    }
    if let Some(kind) = gn1js3_entered_type(ability)
        && json.contains("\"Triggering\"")
    {
        more.extend(
            texts
                .iter()
                .filter_map(|text| gn1js3_entered_kind(text, kind)),
        );
    }
    if json.contains("\"ExileTop\"") {
        more.extend(texts.iter().filter_map(|text| gn1js3_exile_of_player(text)));
        more.extend(texts.iter().filter_map(|text| gn1js3_cards_equal(text)));
    }
    if json.contains("\"Mercenary\"") && json.contains("\"Warlock\"") {
        more.extend(
            texts
                .iter()
                .filter(|text| text.contains("outlaw permanents"))
                .map(|text| text.swap_all("outlaw permanents", "outlaws")),
        );
    }
    if ability.effects().len() == 2 && json.matches("\"Continuous\"").count() == 2 {
        more.extend(texts.iter().filter_map(|text| gn1js3_subject_once(text)));
    }
    if json.contains("{\"OwnerOf\":{\"Target\":0}}") {
        more.extend(
            texts
                .iter()
                .filter(|text| text.contains(" from an opponent's graveyard"))
                .filter(|text| text.contains("its owner loses "))
                .map(|text| text.swap_all("its owner loses ", "that player loses ")),
        );
    }
    super::gn1js3_named::gn1js3_add(texts, &more);
}
