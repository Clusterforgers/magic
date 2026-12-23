//! Damage to a recipient only the trigger or the attachment names (dt1): "that creature", "the player or planeswalker
//! it's attacking", "that creature's controller", "enchanted creature", "its owner"; and counts of what the player
//! dealt the damage has ("equal to the number of artifacts they control"). The ability is written with "you" in their
//! place and the words for "you" are changed.

use super::selectors::type_name;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Bounds, Pred, Ref, Selector, TargetSpec, Targetable};
use crate::trigger::TriggerPattern;
use crate::value::Amount;
use mtg_core::card::CardType;
use serde_json::Value;

/// How many wordings of the stand-in are changed.
pub(super) const DT1_TAKE: usize = 8;

/// The words of "you" in a count and of the player dealt the damage in their place.
const DT1_THEIRS: [(&str, [&str; 2]); 7] = [
    ("you control", ["they control", "that player controls"]),
    ("your hand", ["their hand", "that player's hand"]),
    (
        "your graveyard",
        ["their graveyard", "that player's graveyard"],
    ),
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
        let other = *to == Ref::This && source.as_ref().is_some_and(|source| *source != Ref::This);
        let named = is_named(to) || other;
        // Damage to "you" would be taken for the stand-in, and one recipient is changed.
        if *to == Ref::You || found.is_some() && named {
            return;
        }
        if named {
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
        && player.as_str() == Some("ActivePlayer")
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
            Ref::Dealer | Ref::Attached | Ref::Triggering | Ref::TriggeringFirst | Ref::Target(0)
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
            .map_or_default(|_| vec![Phrase::plain("that player")]),
        // What an attacker attacks (an attack names it; a block does not).
        Ref::Against => when
            .filter(|when| matches!(when, TriggerPattern::Attacks { .. }))
            .map_or_default(|_| {
                vec![
                    Phrase::plain("the player or planeswalker it's attacking"),
                    Phrase::plain("the player or planeswalker that creature is attacking"),
                ]
            }),
        Ref::Dealer => when
            .and_then(dealer_noun)
            .map_or_default(|noun| vec![Phrase::plain(format!("that {noun}"))]),
        Ref::TriggeringFirst => when
            .and_then(|when| subject_noun(when, true))
            .map_or_default(|noun| vec![Phrase::plain(format!("that {noun}"))]),
        // The source itself, dealt damage by another object: "that artifact deals damage equal to its mana value to
        // this creature".
        Ref::This if source.is_some_and(|source| *source != Ref::This) => vec![Phrase::plain("~")],
        Ref::ControllerOf(of) => whose_phrases(ability, of, source, "controller"),
        Ref::OwnerOf(of) => whose_phrases(ability, of, source, "owner"),
        _ => Vec::new(),
    }
}

/// The words of the controller or owner of an object the trigger or the attachment names.
fn whose_phrases(ability: &Ability, of: &Ref, source: Option<&Ref>, whose: &str) -> Vec<Phrase> {
    // The source of the damage is "it": "enchanted creature deals 1 damage to its owner".
    let when = match ability {
        Ability::Triggered { when, .. } => Some(when),
        _ => None,
    };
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
        Ref::Target(0) => match ability.targets().first().map(|spec| &spec.what) {
            Some(Targetable::Object(what)) => Some(target_noun(what)),
            _ => None,
        },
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
        TriggerPattern::Batch(inner) => is_targeted(inner),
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
        TriggerPattern::Batch(inner) => by_opponents(inner),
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
/// sentence; one point for each is also "deals damage equal to the number of artifacts you control to target player"
/// and "deals damage to target player equal to ...".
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
    let saids = if each == 1 {
        super::defining::value_texts(amount)
    } else {
        Vec::new()
    };
    super::written_memo::as_parts(|| {
        for text in written(&stand).into_iter().take(DT1_TAKE) {
            let Some(at) = text.rfind(&dealt) else {
                continue;
            };
            // The count follows the recipient, before the next step of the sentence.
            let rest = &text[at..];
            let end = [".", " and ", ", "]
                .iter()
                .filter_map(|mark| rest.find(mark))
                .min()
                .map_or(text.len(), |end| at + end);
            if text[at..end].contains(" for each ") {
                continue;
            }
            let mut made = vec![format!("{} {counted}{}", &text[..end], &text[end..])];
            if let Some(to) = text[at..end].strip_prefix(" deals 1 damage to ") {
                for said in &saids {
                    let (head, tail) = (&text[..at], &text[end..]);
                    made.push(format!("{head} deals damage equal to {said} to {to}{tail}"));
                    made.push(format!("{head} deals damage to {to} equal to {said}{tail}"));
                }
            }
            for new in made {
                if !texts.contains(&new) {
                    texts.push(new);
                }
            }
        }
    });
}

/// Adds the wordings of an ability whose damage goes to a target that is any number of any targets ("each of up to
/// six targets", "each of two targets") or any target but one ("any other target"): the ability is written for one
/// any target and its words are changed.
pub(super) fn dt1_target_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let hits: Vec<u8> = ability
        .effects()
        .iter()
        .filter_map(|effect| match effect {
            Effect::DealDamage {
                to: Ref::Target(at),
                amount,
                ..
            } if *amount != Amount::Divided => Some(*at),
            _ => None,
        })
        .collect();
    let [at] = hits.as_slice() else {
        return;
    };
    let at = usize::from(*at);
    let Some(spec) = ability.targets().get(at) else {
        return;
    };
    let said = match &spec.what {
        _ if spec.divide.is_some() => return,
        Targetable::AnyTarget => match many_text(&spec.bounds) {
            Some(count) => format!("each of {count} targets"),
            None => return,
        },
        Targetable::Either(kinds) if spec.bounds.is_one() && is_any_other(kinds, at) => {
            "any other target".to_owned()
        }
        _ => return,
    };
    if !super::written_memo::may_join() {
        return;
    }
    let mut stand = ability.clone();
    if let Some(chosen) = stand_targets(&mut stand).and_then(|list| list.get_mut(at)) {
        *chosen = TargetSpec {
            what: Targetable::AnyTarget,
            bounds: Bounds::exactly(&Amount::one()),
            divide: None,
        };
    }
    super::written_memo::as_parts(|| {
        for text in written(&stand).into_iter().take(DT1_TAKE) {
            if text.matches(" to any target").count() != 1 {
                continue;
            }
            let new = text.replacen(" to any target", &format!(" to {said}"), 1);
            if !texts.contains(&new) {
                texts.push(new);
            }
        }
    });
}

/// The targets of an ability, to change.
fn stand_targets(ability: &mut Ability) -> Option<&mut Vec<TargetSpec>> {
    match ability {
        Ability::Spell { targets, .. }
        | Ability::Activated { targets, .. }
        | Ability::Loyalty { targets, .. }
        | Ability::Triggered { targets, .. } => Some(targets),
        _ => None,
    }
}

/// "two", "one or two", "up to six", "up to X": how many targets of more than one.
fn many_text(bounds: &Bounds) -> Option<String> {
    let word = |amount: &Amount| match amount {
        Amount::X => Some("X".to_owned()),
        Amount::Fixed(number) => u32::try_from(*number)
            .ok()
            .and_then(super::amounts::count_word)
            .map(str::to_owned),
        _ => None,
    };
    let max = bounds.max.as_ref()?;
    match (&bounds.min, max) {
        (min, max) if min == max && *max != Amount::one() => word(max),
        (Amount::Fixed(1), Amount::Fixed(2)) => Some("one or two".to_owned()),
        (Amount::Fixed(0), max) if *max != Amount::one() => Some(format!("up to {}", word(max)?)),
        _ => None,
    }
}

/// Whether the kinds are any target but the source or but an earlier target: a player, and a creature, a planeswalker
/// and a battle that are each "other".
fn is_any_other(kinds: &[Targetable], at: usize) -> bool {
    let others = [
        Pred::Other,
        Pred::Not(Box::new(Pred::This)),
        Pred::Not(Box::new(Pred::Is(Ref::Target(0)))),
    ];
    let mut players = 0;
    let mut found: Vec<CardType> = Vec::new();
    for kind in kinds {
        match kind {
            Targetable::Player => players += 1,
            Targetable::Object(selector) => {
                let (other, rest): (Vec<&Pred>, Vec<&Pred>) =
                    selector.0.iter().partition(|pred| others.contains(pred));
                // Other than an earlier target only for a later one.
                if other.len() != 1 || at == 0 && *other[0] == others[2] {
                    return false;
                }
                for pred in rest {
                    match pred {
                        Pred::Type(kind) => found.push(*kind),
                        Pred::AnyOf(options) => {
                            for option in options {
                                let Pred::Type(kind) = option else {
                                    return false;
                                };
                                found.push(*kind);
                            }
                        }
                        _ => return false,
                    }
                }
            }
            _ => return false,
        }
    }
    found.sort_by_key(|kind| type_name(*kind));
    players == 1 && found == [CardType::Battle, CardType::Creature, CardType::Planeswalker]
}

/// The noun of a target object: its one card type ("land", "creature"), "permanent" for more than one.
fn target_noun(what: &Selector) -> String {
    let mut types: Vec<CardType> = Vec::new();
    for pred in &what.0 {
        match pred {
            Pred::Type(kind) => types.push(*kind),
            Pred::AnyOf(options) => {
                types.extend(options.iter().filter_map(|option| match option {
                    Pred::Type(kind) => Some(*kind),
                    _ => None,
                }));
            }
            _ => {}
        }
    }
    match types.as_slice() {
        [kind] => type_name(*kind).to_owned(),
        _ => "permanent".to_owned(),
    }
}

/// The damage of a counted amount said with "equal to" in the wordings the passes above made: "deals damage equal to
/// that creature's toughness to the creature's controller" and "deals damage to the creature's controller equal to
/// ...", from "deals X damage to the creature's controller, where X is that creature's toughness".
pub(super) fn dt1_equal_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let damage: Vec<&Effect> = ability
        .effects()
        .iter()
        .filter(|effect| matches!(effect, Effect::DealDamage { .. }))
        .collect();
    let [Effect::DealDamage { amount, .. }] = damage.as_slice() else {
        return;
    };
    if matches!(amount, Amount::Fixed(_) | Amount::X) {
        return;
    }
    let says_x = |part: &str| {
        part.split(|c: char| !c.is_alphanumeric())
            .any(|word| word == "X")
    };
    let mut more = Vec::new();
    let worded = texts
        .iter()
        .filter(|text| text.contains(" deals X damage to ") && text.contains(", where X is "));
    for text in worded.take(DT1_TAKE) {
        let Some(at) = text.find(" deals X damage to ") else {
            continue;
        };
        let rest = &text[at + " deals X damage to ".len()..];
        let Some(comma) = rest.find(", where X is ") else {
            continue;
        };
        let recipient = &rest[..comma];
        let after = &rest[comma + ", where X is ".len()..];
        let end = after.find('.').unwrap_or(after.len());
        let (value, tail) = after.split_at(end);
        let head = &text[..at];
        if [head, recipient, value, tail]
            .iter()
            .any(|part| says_x(part))
        {
            continue;
        }
        more.push(format!(
            "{head} deals damage to {recipient} equal to {value}{tail}"
        ));
        more.push(format!(
            "{head} deals damage equal to {value} to {recipient}{tail}"
        ));
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
