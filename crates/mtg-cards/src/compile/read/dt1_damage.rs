//! Damage to a recipient only the trigger or the attachment names (dt1): "that creature", "the player or planeswalker
//! it's attacking", "that creature's controller", "enchanted creature", "its owner"; and counts of what the player
//! dealt the damage has ("equal to the number of artifacts they control"). The ability is written with "you" in their
//! place and the words for "you" are changed.

use super::selectors::type_name;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector};
use crate::trigger::TriggerPattern;
use crate::value::Amount;
use mtg_core::card::CardType;
use serde_json::Value;

/// How many wordings of the stand-in are changed.
const DT1_TAKE: usize = 8;

/// The words of "you" in a count and of the player dealt the damage in their place.
const DT1_THEIRS: [(&str, [&str; 2]); 6] = [
    ("you control", ["they control", "that player controls"]),
    ("your hand", ["their hand", "that player's hand"]),
    ("you've cast", ["they've cast", "that player has cast"]),
    ("you've drawn", ["they've drawn", "that player has drawn"]),
    (
        "attached to you",
        ["attached to them", "attached to that player"],
    ),
    ("you own", ["they own", "that player owns"]),
];

/// A recipient's words, and the words that must come before them for the recipient to be the one they name.
struct Phrase {
    /// The words.
    said: String,
    /// The words of the same object earlier in the text ("enchanted land" before "that land's controller").
    after: Option<String>,
}

impl Phrase {
    /// Words that name the recipient wherever they stand.
    fn plain(said: impl Into<String>) -> Self {
        Self {
            said: said.into(),
            after: None,
        }
    }
}

/// Adds the wordings of an ability whose one damage goes to a recipient only its trigger or its attachment names.
pub(super) fn dt1_recipient_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let effects = ability.effects();
    let mut found = None;
    for effect in effects {
        let Effect::DealDamage { to, source, .. } = effect else {
            continue;
        };
        // Damage to "you" would be taken for the stand-in.
        if *to == Ref::You || found.is_some() && is_named(to) {
            return;
        }
        if is_named(to) {
            found = Some((to, source.as_ref()));
        }
    }
    let Some((to, source)) = found else {
        return;
    };
    let phrases = phrases(ability, to, source);
    if phrases.is_empty() || !super::written_memo::may_join() {
        return;
    }
    let mut stand = ability.clone();
    if let Some(list) = stand.effects_mut() {
        for effect in list {
            if let Effect::DealDamage { to: recipient, .. } = effect
                && recipient == to
            {
                *recipient = Ref::You;
            }
        }
    }
    super::written_memo::as_parts(|| {
        for text in written(&stand).into_iter().take(DT1_TAKE) {
            // The recipient after the last damage: "deals 2 damage to you", "deals damage equal to its power to you".
            let Some(at) = text
                .rfind(" damage")
                .and_then(|damage| first_you(&text[damage..], " to you").map(|at| damage + at))
            else {
                continue;
            };
            let (head, tail) = text.split_at(at);
            let tail = &tail[" to you".len()..];
            for phrase in &phrases {
                if phrase
                    .after
                    .as_ref()
                    .is_some_and(|before| !head.contains(before.as_str()))
                {
                    continue;
                }
                let new = format!("{head} to {}{tail}", phrase.said);
                if !texts.contains(&new) {
                    texts.push(new);
                }
            }
        }
    });
}

/// Adds the wordings of an ability whose one damage counts what the player dealt it has: "deals damage to that player
/// equal to the number of artifacts they control", "where X is twice the number of white creatures that player
/// controls".
pub(super) fn dt1_their_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let damage: Vec<usize> = ability
        .effects()
        .iter()
        .enumerate()
        .filter(|(_, effect)| matches!(effect, Effect::DealDamage { .. }))
        .map(|(at, _)| at)
        .collect();
    let [at] = damage.as_slice() else {
        return;
    };
    let Some(Effect::DealDamage { to, amount, .. }) = ability.effects().get(*at) else {
        return;
    };
    let Ok(counted) = serde_json::to_value(amount) else {
        return;
    };
    let mut players = Vec::new();
    owners(&counted, &mut players);
    let Some(player) = players.first() else {
        return;
    };
    let you = Value::from("You");
    if players.iter().any(|other| other != player)
        || *player == you
        || contains(&counted, &you)
        || !same_player(ability, to, player)
    {
        return;
    }
    let mut changed = counted.clone();
    replace_owners(&mut changed, player, &you);
    let Ok(changed) = serde_json::from_value(changed) else {
        return;
    };
    let mut stand = ability.clone();
    if let Some(Effect::DealDamage { amount, .. }) =
        stand.effects_mut().and_then(|list| list.get_mut(*at))
    {
        *amount = changed;
    }
    if !super::written_memo::may_join() {
        return;
    }
    super::written_memo::as_parts(|| {
        for text in written(&stand).into_iter().take(DT1_TAKE) {
            let Some(at) = text.rfind(" damage") else {
                continue;
            };
            let (head, tail) = text.split_at(at);
            let said: Vec<_> = DT1_THEIRS
                .iter()
                .filter(|(you, _)| tail.contains(you))
                .collect();
            let [(you, theirs)] = said.as_slice() else {
                continue;
            };
            if tail.matches(you).count() != 1 {
                continue;
            }
            for their in theirs {
                let new = format!("{head}{}", tail.replacen(you, their, 1));
                if !texts.contains(&new) {
                    texts.push(new);
                }
            }
        }
    });
}

/// Whether the damage of a count about `player` goes to that same player: the same reference, or the player whose
/// step it is in a trigger at the beginning of each player's step.
fn same_player(ability: &Ability, to: &Ref, player: &Value) -> bool {
    let Ok(to_json) = serde_json::to_value(to) else {
        return false;
    };
    if to_json == *player {
        return true;
    }
    let each_step = matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::StepBegins { whose, .. },
            ..
        } if matches!(whose, Ref::EachPlayer | Ref::Opponents)
    );
    each_step
        && matches!(to, Ref::Triggering | Ref::TriggeringPlayer)
        && *player == Value::from("ActivePlayer")
}

/// The players a count names as the one whose things it counts.
fn owners(value: &Value, found: &mut Vec<Value>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if matches!(
                    key.as_str(),
                    "ControlledBy" | "OwnedBy" | "AttachedTo" | "who"
                ) {
                    found.push(child.clone());
                } else {
                    owners(child, found);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|child| owners(child, found)),
        _ => {}
    }
}

/// The count with `you` for the player whose things it counts.
fn replace_owners(value: &mut Value, player: &Value, you: &Value) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                if matches!(
                    key.as_str(),
                    "ControlledBy" | "OwnedBy" | "AttachedTo" | "who"
                ) && child == player
                {
                    *child = you.clone();
                } else {
                    replace_owners(child, player, you);
                }
            }
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|child| replace_owners(child, player, you)),
        _ => {}
    }
}

/// Whether the value holds `wanted` anywhere.
fn contains(value: &Value, wanted: &Value) -> bool {
    value == wanted
        || match value {
            Value::Object(map) => map.values().any(|child| contains(child, wanted)),
            Value::Array(items) => items.iter().any(|child| contains(child, wanted)),
            _ => false,
        }
}

/// Where the first `words` stand as whole words ("to you", not "to your").
fn first_you(text: &str, words: &str) -> Option<usize> {
    text.match_indices(words)
        .filter(|(at, _)| {
            text[at + words.len()..]
                .chars()
                .next()
                .is_none_or(|next| !next.is_alphanumeric() && next != '\'')
        })
        .map(|(at, _)| at)
        .next()
}

/// Whether the writers have no words of their own for the recipient and this module has.
fn is_named(to: &Ref) -> bool {
    match to {
        Ref::Dealer
        | Ref::Against
        | Ref::Attached
        | Ref::ActivePlayer
        | Ref::Defending
        | Ref::TriggeringFirst => true,
        Ref::ControllerOf(of) | Ref::OwnerOf(of) => matches!(
            **of,
            Ref::Dealer | Ref::Attached | Ref::Triggering | Ref::TriggeringFirst
        ),
        _ => false,
    }
}

/// The words of the recipient in the ability.
fn phrases(ability: &Ability, to: &Ref, source: Option<&Ref>) -> Vec<Phrase> {
    let when = match ability {
        Ability::Triggered { when, .. } => Some(when),
        _ => None,
    };
    match to {
        Ref::Attached => attached_phrases(""),
        Ref::Defending => vec![Phrase::plain("defending player")],
        // The player whose step begins.
        Ref::ActivePlayer => when
            .filter(|when| {
                matches!(when, TriggerPattern::StepBegins { whose, .. }
                    if matches!(whose, Ref::EachPlayer | Ref::Opponents))
            })
            .map(|_| vec![Phrase::plain("that player")])
            .unwrap_or_default(),
        // What an attacker attacks (an attack names it; a block does not).
        Ref::Against => when
            .filter(|when| matches!(when, TriggerPattern::Attacks { .. }))
            .map(|_| {
                vec![
                    Phrase::plain("the player or planeswalker it's attacking"),
                    Phrase::plain("the player or planeswalker that creature is attacking"),
                ]
            })
            .unwrap_or_default(),
        Ref::Dealer => when
            .and_then(dealer_noun)
            .map(|noun| vec![Phrase::plain(format!("that {noun}"))])
            .unwrap_or_default(),
        Ref::TriggeringFirst => when
            .and_then(|when| subject_noun(when, true))
            .map(|noun| vec![Phrase::plain(format!("that {noun}"))])
            .unwrap_or_default(),
        Ref::ControllerOf(of) => whose_phrases(when, of, source, "controller"),
        Ref::OwnerOf(of) => whose_phrases(when, of, source, "owner"),
        _ => Vec::new(),
    }
}

/// The words of the controller or owner of an object the trigger or the attachment names.
fn whose_phrases(
    when: Option<&TriggerPattern>,
    of: &Ref,
    source: Option<&Ref>,
    whose: &str,
) -> Vec<Phrase> {
    // The source of the damage is "it": "enchanted creature deals 1 damage to its owner".
    let mut out = Vec::new();
    if source == Some(of) {
        out.push(Phrase::plain(format!("its {whose}")));
    }
    let noun = match of {
        Ref::Attached => {
            out.extend(attached_phrases(&format!("'s {whose}")));
            return out;
        }
        Ref::Dealer => {
            if let Some(when) = when
                && is_targeted(when)
            {
                out.push(Phrase::plain(format!("that spell or ability's {whose}")));
                if whose == "controller" && by_opponents(when) {
                    out.push(Phrase::plain("that player"));
                }
                return out;
            }
            when.and_then(dealer_noun)
        }
        Ref::Triggering => when.and_then(|when| subject_noun(when, false)),
        Ref::TriggeringFirst => when.and_then(|when| subject_noun(when, true)),
        _ => None,
    };
    if let Some(noun) = noun {
        out.push(Phrase::plain(format!("that {noun}'s {whose}")));
        out.push(Phrase::plain(format!("the {noun}'s {whose}")));
    }
    out
}

/// "enchanted creature", "equipped creature", "enchanted land", and "that land" after "enchanted land", with `tail`
/// after each ("'s controller").
fn attached_phrases(tail: &str) -> Vec<Phrase> {
    let mut out = vec![Phrase::plain(format!("equipped creature{tail}"))];
    for noun in ["creature", "permanent", "artifact", "land", "planeswalker"] {
        out.push(Phrase::plain(format!("enchanted {noun}{tail}")));
        out.push(Phrase {
            said: format!("that {noun}{tail}"),
            after: Some(format!("nchanted {noun}")),
        });
    }
    out
}

/// Whether the trigger is about a spell or ability that targets.
fn is_targeted(when: &TriggerPattern) -> bool {
    match when {
        TriggerPattern::BecomesTarget { .. } | TriggerPattern::PlayerBecomesTarget { .. } => true,
        TriggerPattern::AnyOf(patterns) => patterns.iter().all(is_targeted),
        _ => false,
    }
}

/// Whether every targeting the trigger is about is by a spell or ability an opponent controls.
fn by_opponents(when: &TriggerPattern) -> bool {
    match when {
        TriggerPattern::BecomesTarget { by, .. }
        | TriggerPattern::PlayerBecomesTarget { by, .. } => {
            by.0.contains(&Pred::ControlledBy(Ref::Opponents))
        }
        TriggerPattern::AnyOf(patterns) => patterns.iter().all(by_opponents),
        _ => false,
    }
}

/// The noun of the object that did what the trigger is about (`Ref::Dealer`): the blocker, the source of the damage.
fn dealer_noun(when: &TriggerPattern) -> Option<String> {
    match when {
        TriggerPattern::Blocks { what, .. } if !is_this(what) => Some(noun(what)),
        TriggerPattern::BecomesBlocked {
            by, once: false, ..
        } if !by.0.is_empty() && !is_this(by) => Some(noun(by)),
        TriggerPattern::DealsDamage { source, .. } if !is_this(source) && !source.0.is_empty() => {
            source_noun(source)
        }
        TriggerPattern::Batch(inner) => dealer_noun(inner),
        _ => None,
    }
}

/// The noun of the object the trigger is about (`Ref::Triggering`, or with `first` `Ref::TriggeringFirst`): what
/// moved, attacked, became blocked or was dealt damage; none when the event is about more than one object or about
/// the source itself.
fn subject_noun(when: &TriggerPattern, first: bool) -> Option<String> {
    match when {
        TriggerPattern::ZoneChange { what, .. }
        | TriggerPattern::Attacks { what }
        | TriggerPattern::AttacksPlayerOrPlaneswalker { what, .. }
        | TriggerPattern::BecomesBlocked { what, .. }
            if !is_this(what) =>
        {
            Some(noun(what))
        }
        // A block is about the blocker and the attacker; the first is the blocker.
        TriggerPattern::Blocks { what, .. } if first && !is_this(what) => Some(noun(what)),
        TriggerPattern::DealsDamage {
            to: Some(Ref::Attached),
            ..
        } => Some("creature".to_owned()),
        TriggerPattern::DealsDamage {
            to: Some(Ref::Each(what)),
            ..
        } if !is_this(what) => Some(noun(what)),
        TriggerPattern::Batch(inner) => subject_noun(inner, first),
        _ => None,
    }
}

/// The noun of a source of damage: "creature", "spell", "Archer".
fn source_noun(source: &Selector) -> Option<String> {
    let spells = |preds: &[Pred]| {
        !preds.is_empty()
            && preds
                .iter()
                .all(|pred| matches!(pred, Pred::Type(CardType::Instant | CardType::Sorcery)))
    };
    if source
        .0
        .iter()
        .any(|pred| matches!(pred, Pred::AnyOf(options) if spells(options)))
        || spells(&source.0)
    {
        return Some("spell".to_owned());
    }
    let named = noun(source);
    (named != "creature"
        || source.0.iter().any(|pred| {
            matches!(
                pred,
                Pred::Type(CardType::Creature) | Pred::Is(Ref::Attached)
            )
        }))
    .then_some(named)
}

/// The noun of an object in combat or on the battlefield: its one card type, else its one subtype, else "creature".
fn noun(what: &Selector) -> String {
    let types: Vec<CardType> = what
        .0
        .iter()
        .filter_map(|pred| match pred {
            Pred::Type(kind) => Some(*kind),
            _ => None,
        })
        .collect();
    if let [kind] = types.as_slice() {
        return type_name(*kind).to_owned();
    }
    let subtypes: Vec<&str> = what
        .0
        .iter()
        .filter_map(|pred| match pred {
            Pred::Subtype(kind) => Some(kind.0.as_str()),
            _ => None,
        })
        .collect();
    match subtypes.as_slice() {
        [kind] if types.is_empty() => (*kind).to_owned(),
        _ => "creature".to_owned(),
    }
}

/// Whether the selector names the source itself.
fn is_this(what: &Selector) -> bool {
    what.0.contains(&Pred::This)
}

/// Adds the wordings of an ability whose one damage is a multiple of an amount ("damage equal to twice its power",
/// "twice X damage", "where X is three times the number of ..."): the ability is written with the amount itself and
/// the multiple put before its words.
pub(super) fn dt1_times_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let damage: Vec<usize> = ability
        .effects()
        .iter()
        .enumerate()
        .filter(|(_, effect)| matches!(effect, Effect::DealDamage { .. }))
        .map(|(at, _)| at)
        .collect();
    let [at] = damage.as_slice() else {
        return;
    };
    let Some(Effect::DealDamage {
        amount: Amount::Times { by, of },
        ..
    }) = ability.effects().get(*at)
    else {
        return;
    };
    if matches!(**of, Amount::Fixed(_)) || !super::written_memo::may_join() {
        return;
    }
    let times = match by {
        2 => "twice".to_owned(),
        3.. => match u32::try_from(*by).ok().and_then(super::amounts::count_word) {
            Some(word) => format!("{word} times"),
            None => return,
        },
        _ => return,
    };
    let mut stand = ability.clone();
    if let Some(Effect::DealDamage { amount, .. }) =
        stand.effects_mut().and_then(|list| list.get_mut(*at))
    {
        *amount = (**of).clone();
    }
    let x = **of == Amount::X;
    super::written_memo::as_parts(|| {
        for text in written(&stand).into_iter().take(2 * DT1_TAKE) {
            let Some(at) = text.rfind(" deals ") else {
                continue;
            };
            let (head, tail) = text.split_at(at);
            let marks: &[&str] = if x {
                &[" X damage"]
            } else {
                &["equal to ", "where X is "]
            };
            let found: Vec<(usize, &str)> = marks
                .iter()
                .flat_map(|mark| tail.match_indices(mark))
                .collect();
            let [(at, mark)] = found.as_slice() else {
                continue;
            };
            let new = if x {
                format!("{head}{} {times}{}", &tail[..*at], &tail[*at..])
            } else {
                let after = at + mark.len();
                format!("{head}{}{times} {}", &tail[..after], &tail[after..])
            };
            if !texts.contains(&new) {
                texts.push(new);
            }
        }
    });
}

/// Adds the wordings of an ability whose one damage is a number of points for each thing counted ("deals 2 damage to
/// you for each Treasure you control"): the ability is written with that number and the count put at the end of its
/// sentence.
pub(super) fn dt1_for_each_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let damage: Vec<usize> = ability
        .effects()
        .iter()
        .enumerate()
        .filter(|(_, effect)| matches!(effect, Effect::DealDamage { .. }))
        .map(|(at, _)| at)
        .collect();
    let [at] = damage.as_slice() else {
        return;
    };
    let Some(Effect::DealDamage { amount, .. }) = ability.effects().get(*at) else {
        return;
    };
    let Some((Amount::Fixed(each), counted)) = super::amounts::counted_parts(amount) else {
        return;
    };
    if !super::written_memo::may_join() {
        return;
    }
    let mut stand = ability.clone();
    if let Some(Effect::DealDamage { amount, .. }) =
        stand.effects_mut().and_then(|list| list.get_mut(*at))
    {
        *amount = Amount::Fixed(each);
    }
    let dealt = format!(" deals {each} damage ");
    super::written_memo::as_parts(|| {
        for text in written(&stand).into_iter().take(DT1_TAKE) {
            let Some(at) = text.rfind(&dealt) else {
                continue;
            };
            let end = text[at..].find('.').map_or(text.len(), |end| at + end);
            let new = format!("{} {counted}{}", &text[..end], &text[end..]);
            if !texts.contains(&new) {
                texts.push(new);
            }
        }
    });
}
